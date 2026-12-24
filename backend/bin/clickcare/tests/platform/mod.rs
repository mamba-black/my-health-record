//! Operadores de la plataforma y auditoría contra Postgres y por gRPC.

mod clinics;

use crate::support::{authed, sign_up};
use crate::{TestEnv, test_env};
use ::platform::application::integration::{
    ClinicAdministration, GoogleAccount, GoogleAccountVerifier,
};
use ::platform::application::sign_in_usecase::SignInUseCases;
use ::platform::infrastructure::config::{self, PlatformConfig};
use ::platform::infrastructure::totp::{code_for, step_at};
use base64::Engine;
use base64::engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD};
use clickcare::infrastructure::cli::OperatorCommand;
use clickcare::infrastructure::grpc::platform_admin_api_client::PlatformAdminApiClient;
use clickcare::infrastructure::grpc::platform_auth_api_client::PlatformAuthApiClient;
use clickcare::infrastructure::grpc::user_api_client::UserApiClient;
use clickcare::infrastructure::grpc::{
    AuditEventInfo, GetProfileRequirementsRequest, ListAuditEventsRequest, OperatorSession,
    OperatorSignInRequest, SearchPatientRequest, SignUpIntent,
    patient_api_client::PatientApiClient,
};
use clickcare::infrastructure::operator_cli;
use jiff::{Timestamp, ToSpan};
use platform::application::integration::SupportClinic;
use platform::domain::error::PlatformError;
use platform::domain::support::SupportAgenda;
use postgres::{Client, NoTls};
use rstest::rstest;
use std::sync::Arc;
use tonic::Code;
use uuid::Uuid;

/// Claves de plataforma de las pruebas; las usan también las APIs del arnés.
pub fn config() -> PlatformConfig {
    PlatformConfig::from_values(
        Some("clave-de-operadores-para-las-pruebas"),
        Some(&STANDARD.encode([42u8; 32])),
        None,
    )
    .expect("claves válidas")
    .expect("claves presentes")
}

/// Operador dado de alta por línea de comandos.
struct TestOperator {
    email: String,
    subject: String,
    secret: Vec<u8>,
}

async fn cli(env: &TestEnv, command: OperatorCommand) -> Result<String, String> {
    let mut output = Vec::new();
    operator_cli::run(command, &env.pg_connection_string, &config(), &mut output)
        .await
        .map_err(|error| error.to_string())?;
    Ok(String::from_utf8(output).expect("texto"))
}

fn secret_in(message: &str) -> Vec<u8> {
    let (_, rest) = message.split_once("secret=").expect("secreto");
    let secret = rest.split('&').next().expect("secreto");
    data_encoding::BASE32_NOPAD
        .decode(secret.as_bytes())
        .expect("base32")
}

async fn add_operator(env: &TestEnv) -> TestOperator {
    let id = Uuid::now_v7().simple().to_string();
    let email = format!("operador-{id}@example.com");
    let message = cli(
        env,
        OperatorCommand::Add {
            email: email.clone(),
            support: false,
        },
    )
    .await
    .expect("alta");
    TestOperator {
        email,
        subject: format!("sub-{id}"),
        secret: secret_in(&message),
    }
}

impl TestOperator {
    fn code_at(&self, now: Timestamp) -> String {
        code_for(&self.secret, step_at(now))
    }

    /// Un código que no es válido en `now` ni en los pasos vecinos.
    fn wrong_code(&self, now: Timestamp) -> String {
        let step = step_at(now);
        let valid: Vec<String> = (step - 2..=step + 2)
            .map(|step| code_for(&self.secret, step))
            .collect();
        (0..10)
            .map(|number| format!("{number:06}"))
            .find(|code| !valid.contains(code))
            .expect("código inválido")
    }

    fn id_token(&self, email_verified: bool) -> String {
        let exp = Timestamp::now().as_second() + 3600;
        let payload = format!(
            r#"{{"sub":"{}","email":"{}","email_verified":{email_verified},"exp":{exp}}}"#,
            self.subject, self.email
        );
        format!(
            "{}.{}.signature",
            URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256","typ":"JWT"}"#),
            URL_SAFE_NO_PAD.encode(payload)
        )
    }
}

async fn grpc_sign_in(
    env: &TestEnv,
    id_token: String,
    totp_code: String,
) -> Result<OperatorSession, tonic::Status> {
    PlatformAuthApiClient::connect(env.grpc_addr.clone())
        .await
        .expect("conexión")
        .sign_in(OperatorSignInRequest {
            id_token,
            totp_code,
        })
        .await
        .map(tonic::Response::into_inner)
}

async fn list_audit(
    env: &TestEnv,
    token: &str,
    request: ListAuditEventsRequest,
) -> Result<Vec<AuditEventInfo>, tonic::Status> {
    PlatformAdminApiClient::connect(env.grpc_addr.clone())
        .await
        .expect("conexión")
        .list_audit_events(authed(request, token))
        .await
        .map(|response| response.into_inner().events)
}

/// Google simulado: el token es `sub|correo`.
struct FakeGoogle;

#[async_trait::async_trait]
impl GoogleAccountVerifier for FakeGoogle {
    async fn verify(&self, id_token: &str) -> Result<GoogleAccount, PlatformError> {
        let (subject, email) = id_token.split_once('|').expect("sub|correo");
        Ok(GoogleAccount {
            subject: subject.to_string(),
            email: email.to_string(),
        })
    }
}

/// Puerto de clínicas con las dependencias reales.
async fn clinic_administration(url: &str) -> Arc<dyn ClinicAdministration> {
    clickcare::infrastructure::build_services(
        Some(url.to_string()),
        user::infrastructure::config::DIOverrides::default(),
    )
    .await
    .expect("servicios")
    .platform_ports
    .clinics
}

struct NoSupport;

#[async_trait::async_trait]
impl SupportClinic for NoSupport {
    async fn agenda(
        &self,
        _organization_id: &uuid::Uuid,
        _now: jiff::Timestamp,
    ) -> Result<SupportAgenda, PlatformError> {
        Ok(SupportAgenda::default())
    }

    async fn send_code(&self, _to: &str, _clinic: &str, _code: &str) -> Result<(), PlatformError> {
        Err(PlatformError::CodeNotSent)
    }
}

/// Casos de uso con reloj a elección.
async fn sign_in_use_cases(env: &TestEnv) -> Arc<SignInUseCases> {
    config::new(
        &env.pg_connection_string,
        &self::config(),
        Arc::new(FakeGoogle),
        clinic_administration(&env.pg_connection_string).await,
        Arc::new(NoSupport),
    )
    .await
    .expect("plataforma")
    .sign_in
}

async fn try_code(
    use_cases: &SignInUseCases,
    operator: &TestOperator,
    code: &str,
    now: Timestamp,
) -> bool {
    let id_token = format!("{}|{}", operator.subject, operator.email);
    match use_cases.sign_in(&id_token, code, now).await {
        Ok(_) => true,
        Err(PlatformError::SignInRejected) => false,
        Err(error) => panic!("error inesperado: {error}"),
    }
}

#[rstest]
#[tokio::test]
async fn el_operador_ingresa_y_su_actividad_queda_auditada(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let operator = add_operator(test_env).await;
    let code = operator.code_at(Timestamp::now());
    let session = grpc_sign_in(test_env, operator.id_token(true), code.clone())
        .await
        .expect("ingreso");
    assert_eq!(session.email, operator.email);

    let reused = grpc_sign_in(test_env, operator.id_token(true), code)
        .await
        .expect_err("código repetido");
    assert_eq!(reused.code(), Code::Unauthenticated);

    let own = |before_id: Option<String>, limit: u32, operator_id: Option<String>| {
        ListAuditEventsRequest {
            operator_id,
            before_id,
            limit,
            ..Default::default()
        }
    };
    let recent = list_audit(test_env, &session.access_token, own(None, 0, None))
        .await
        .expect("auditoría");
    let signed_in = recent
        .iter()
        .find(|event| event.actor_email.as_deref() == Some(operator.email.as_str()))
        .expect("ingreso auditado");
    assert_eq!(signed_in.operation, "OPERATOR_SIGNED_IN");
    let added = recent
        .iter()
        .find(|event| event.after.get("email") == Some(&operator.email))
        .expect("alta auditada");
    assert_eq!(
        (added.actor_type.as_str(), added.operation.as_str()),
        ("CLI", "OPERATOR_ADDED")
    );
    let secret = data_encoding::BASE32_NOPAD.encode(&operator.secret);
    assert!(!format!("{recent:?}").contains(&secret));

    // La consulta anterior también quedó registrada; se pagina de a un evento.
    let operator_id = signed_in.actor_id.clone();
    let first = list_audit(
        test_env,
        &session.access_token,
        own(None, 1, operator_id.clone()),
    )
    .await
    .expect("primera página");
    assert_eq!(first.len(), 1);
    assert_eq!(first[0].operation, "AUDIT_LISTED");
    let second = list_audit(
        test_env,
        &session.access_token,
        own(Some(first[0].id.clone()), 1, operator_id),
    )
    .await
    .expect("segunda página");
    assert_eq!(second[0].operation, "OPERATOR_SIGNED_IN");

    let future = ListAuditEventsRequest {
        from: Some(Timestamp::now().as_second() + 3600),
        ..Default::default()
    };
    assert!(
        list_audit(test_env, &session.access_token, future)
            .await
            .expect("filtro por fecha")
            .is_empty()
    );
}

#[rstest]
#[tokio::test]
async fn las_sesiones_de_operador_y_de_clinica_no_se_mezclan(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let operator = add_operator(test_env).await;
    let session = grpc_sign_in(
        test_env,
        operator.id_token(true),
        operator.code_at(Timestamp::now()),
    )
    .await
    .expect("ingreso");
    let owner = sign_up(test_env, "Dueno", SignUpIntent::IntentClinicOwner).await;

    let patients = PatientApiClient::connect(test_env.grpc_addr.clone())
        .await
        .expect("conexión")
        .search_patient(authed(
            SearchPatientRequest::default(),
            &session.access_token,
        ))
        .await
        .expect_err("operador en la API de pacientes");
    assert_eq!(patients.code(), Code::Unauthenticated);
    let profile = UserApiClient::connect(test_env.grpc_addr.clone())
        .await
        .expect("conexión")
        .get_profile_requirements(authed(
            GetProfileRequirementsRequest::default(),
            &session.access_token,
        ))
        .await
        .expect_err("operador en la API de cuentas");
    assert_eq!(profile.code(), Code::Unauthenticated);

    for token in [&owner.access_token, &owner.refresh_token] {
        let denied = list_audit(test_env, token, ListAuditEventsRequest::default())
            .await
            .expect_err("dueño en la API de plataforma");
        assert_eq!(denied.code(), Code::Unauthenticated);
    }

    // Al desactivarlo, su sesión vigente deja de valer en la siguiente petición.
    let disable = OperatorCommand::Disable {
        email: operator.email.clone(),
    };
    cli(test_env, disable.clone()).await.expect("baja");
    let disabled = list_audit(
        test_env,
        &session.access_token,
        ListAuditEventsRequest::default(),
    )
    .await
    .expect_err("operador desactivado");
    assert_eq!(disabled.code(), Code::Unauthenticated);
    cli(test_env, disable).await.expect_err("ya desactivado");
}

#[rstest]
#[tokio::test]
async fn el_ingreso_rechazado_no_revela_el_motivo(#[future(awt)] test_env: &'static TestEnv) {
    let operator = add_operator(test_env).await;
    let now = Timestamp::now();
    let stranger = TestOperator {
        email: format!("ajeno-{}@example.com", Uuid::now_v7().simple()),
        subject: Uuid::now_v7().to_string(),
        secret: operator.secret.clone(),
    };
    let mut messages = Vec::new();
    for (id_token, code) in [
        (stranger.id_token(true), stranger.code_at(now)),
        (operator.id_token(false), operator.code_at(now)),
        (operator.id_token(true), operator.wrong_code(now)),
        (operator.id_token(true), String::new()),
        ("no-es-un-token".to_string(), operator.code_at(now)),
    ] {
        let status = grpc_sign_in(test_env, id_token, code)
            .await
            .expect_err("rechazo");
        assert_eq!(status.code(), Code::Unauthenticated);
        messages.push(status.message().to_string());
    }
    messages.dedup();
    assert_eq!(messages.len(), 1, "{messages:?}");
}

#[rstest]
#[tokio::test]
async fn cinco_fallos_bloquean_quince_minutos(#[future(awt)] test_env: &'static TestEnv) {
    let operator = add_operator(test_env).await;
    let use_cases = sign_in_use_cases(test_env).await;
    let now = Timestamp::now();

    // Intentos simultáneos: el límite se cuenta antes de verificar.
    let wrong = operator.wrong_code(now);
    let attempts = tokio::join!(
        try_code(&use_cases, &operator, &wrong, now),
        try_code(&use_cases, &operator, &wrong, now),
        try_code(&use_cases, &operator, &wrong, now),
        try_code(&use_cases, &operator, &wrong, now),
        try_code(&use_cases, &operator, &wrong, now),
    );
    assert_eq!(attempts, (false, false, false, false, false));

    let locked = now + 14.minutes();
    assert!(!try_code(&use_cases, &operator, &operator.code_at(locked), locked).await);
    let unlocked = now + 16.minutes();
    assert!(try_code(&use_cases, &operator, &operator.code_at(unlocked), unlocked).await);

    // El ingreso correcto reinicia la cuenta: cuatro fallos más no bloquean.
    let later = unlocked + 2.minutes();
    let wrong = operator.wrong_code(later);
    for _ in 0..4 {
        assert!(!try_code(&use_cases, &operator, &wrong, later).await);
    }
    assert!(try_code(&use_cases, &operator, &operator.code_at(later), later).await);
}

#[rstest]
#[tokio::test]
async fn un_mismo_codigo_no_abre_dos_sesiones_a_la_vez(#[future(awt)] test_env: &'static TestEnv) {
    let operator = add_operator(test_env).await;
    let use_cases = sign_in_use_cases(test_env).await;
    let now = Timestamp::now();
    let code = operator.code_at(now);
    let (one, other) = tokio::join!(
        try_code(&use_cases, &operator, &code, now),
        try_code(&use_cases, &operator, &code, now),
    );
    assert!(one ^ other, "solo un ingreso: {one} {other}");
}

#[rstest]
#[tokio::test]
async fn el_primer_ingreso_fija_la_cuenta_de_google(#[future(awt)] test_env: &'static TestEnv) {
    let mut operator = add_operator(test_env).await;
    let use_cases = sign_in_use_cases(test_env).await;
    let now = Timestamp::now();
    assert!(try_code(&use_cases, &operator, &operator.code_at(now), now).await);
    let subject = std::mem::replace(&mut operator.subject, "otra-cuenta".to_string());
    let later = now + 2.minutes();
    assert!(!try_code(&use_cases, &operator, &operator.code_at(later), later).await);
    operator.subject = subject;
    assert!(try_code(&use_cases, &operator, &operator.code_at(later), later).await);
}

#[rstest]
#[tokio::test]
async fn el_segundo_factor_se_guarda_cifrado_y_se_puede_cambiar(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let mut operator = add_operator(test_env).await;
    let (url, email) = (
        test_env.pg_connection_string.clone(),
        operator.email.clone(),
    );
    let stored: Vec<u8> = tokio::task::spawn_blocking(move || {
        Client::connect(&url, NoTls)
            .expect("conexión")
            .query_one(
                "select totp_secret_encrypted from platform.operator where email = $1",
                &[&email],
            )
            .expect("consulta")
            .get(0)
    })
    .await
    .expect("tarea");
    assert!(
        !stored
            .windows(operator.secret.len())
            .any(|part| part == operator.secret)
    );

    cli(
        test_env,
        OperatorCommand::Add {
            email: operator.email.to_uppercase(),
            support: false,
        },
    )
    .await
    .expect_err("ya existe");

    let message = cli(
        test_env,
        OperatorCommand::ResetTotp {
            email: operator.email.clone(),
        },
    )
    .await
    .expect("nuevo segundo factor");
    let old_secret = std::mem::replace(&mut operator.secret, secret_in(&message));
    let use_cases = sign_in_use_cases(test_env).await;
    let now = Timestamp::now();
    let old_code = code_for(&old_secret, step_at(now));
    if old_code != operator.code_at(now) {
        assert!(!try_code(&use_cases, &operator, &old_code, now).await);
    }
    assert!(try_code(&use_cases, &operator, &operator.code_at(now), now).await);
}

/// Si el evento no se puede guardar, el cambio se revierte.
#[rstest]
#[tokio::test]
async fn sin_auditoria_no_hay_cambio(#[future(awt)] test_env: &'static TestEnv) {
    // Base propia: la prueba rompe la auditoría a propósito.
    let database = format!("audit_{}", Uuid::now_v7().simple());
    let admin_url = test_env.pg_connection_string.clone();
    let url = admin_url.replacen("/postgres?", &format!("/{database}?"), 1);
    let execute = |url: String, statement: String| {
        tokio::task::spawn_blocking(move || {
            Client::connect(&url, NoTls)
                .expect("conexión")
                .batch_execute(&statement)
                .expect("sentencia");
        })
    };
    execute(admin_url.clone(), format!("create database {database}"))
        .await
        .expect("crear la base");
    clickcare::infrastructure::migration::run(&url)
        .await
        .expect("migrar");
    let env = TestEnv {
        grpc_addr: String::new(),
        pg_connection_string: url.clone(),
    };
    let operator = add_operator(&env).await;
    execute(
        url.clone(),
        "alter table platform.audit_event add constraint ck_broken check (false) not valid"
            .to_string(),
    )
    .await
    .expect("romper la auditoría");

    cli(
        &env,
        OperatorCommand::Disable {
            email: operator.email.clone(),
        },
    )
    .await
    .expect_err("sin auditoría");
    let new_email = "nuevo@example.com".to_string();
    cli(
        &env,
        OperatorCommand::Add {
            email: new_email,
            support: false,
        },
    )
    .await
    .expect_err("sin auditoría");

    let operators: Vec<(String, bool)> = tokio::task::spawn_blocking(move || {
        Client::connect(&url, NoTls)
            .expect("conexión")
            .query("select email, active from platform.operator", &[])
            .expect("consulta")
            .into_iter()
            .map(|row| (row.get(0), row.get(1)))
            .collect()
    })
    .await
    .expect("tarea");
    assert_eq!(operators, vec![(operator.email, true)]);

    execute(admin_url, format!("drop database {database} with (force)"))
        .await
        .expect("borrar la base");
}

/// Los demás contextos registran con `platform.record_audit` en su transacción.
#[rstest]
#[tokio::test]
async fn la_auditoria_se_filtra_por_clinica_red_y_fechas(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let operator = add_operator(test_env).await;
    let session = grpc_sign_in(
        test_env,
        operator.id_token(true),
        operator.code_at(Timestamp::now()),
    )
    .await
    .expect("ingreso");
    let (network_id, clinic_id, other_clinic_id) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    let url = test_env.pg_connection_string.clone();
    tokio::task::spawn_blocking(move || {
        let mut client = Client::connect(&url, NoTls).expect("conexión");
        for (clinic, reason) in [
            (clinic_id, "primero"),
            (clinic_id, "segundo"),
            (other_clinic_id, "otra"),
        ] {
            client
                .execute(
                    "select platform.record_audit($1, 'CLI', null, 'TEST', $2, $3, $4, \
                       '{\"status\": \"ACTIVE\"}', '{\"status\": \"SUSPENDED\"}')",
                    &[&Uuid::now_v7(), &network_id, &clinic, &reason],
                )
                .expect("registrar");
        }
    })
    .await
    .expect("tarea");

    let reasons = async |request: ListAuditEventsRequest| -> Vec<String> {
        list_audit(test_env, &session.access_token, request)
            .await
            .expect("consulta")
            .into_iter()
            .filter(|event| event.operation == "TEST")
            .filter_map(|event| event.reason)
            .collect()
    };
    let clinic = ListAuditEventsRequest {
        organization_id: Some(clinic_id.to_string()),
        ..Default::default()
    };
    assert_eq!(reasons(clinic.clone()).await, ["segundo", "primero"]);
    let network = ListAuditEventsRequest {
        network_id: Some(network_id.to_string()),
        ..Default::default()
    };
    assert_eq!(reasons(network).await, ["otra", "segundo", "primero"]);

    let now = Timestamp::now().as_second();
    let within = ListAuditEventsRequest {
        from: Some(now - 600),
        until: Some(now + 600),
        ..clinic.clone()
    };
    assert_eq!(reasons(within).await.len(), 2);
    let earlier = ListAuditEventsRequest {
        until: Some(now - 600),
        ..clinic.clone()
    };
    assert!(reasons(earlier).await.is_empty());

    let events = list_audit(test_env, &session.access_token, clinic)
        .await
        .expect("consulta");
    let change = events
        .iter()
        .find(|event| event.operation == "TEST")
        .expect("cambio");
    assert_eq!(change.before["status"], "ACTIVE");
    assert_eq!(change.after["status"], "SUSPENDED");

    let invalid = list_audit(
        test_env,
        &session.access_token,
        ListAuditEventsRequest {
            network_id: Some("no-es-uuid".to_string()),
            ..Default::default()
        },
    )
    .await
    .expect_err("identificador inválido");
    assert_eq!(invalid.code(), Code::InvalidArgument);
}

/// Un pooler puede entregar conexiones con el `search_path` anterior a V14: las tablas de
/// `platform` y `subscription` se deben encontrar igual.
#[rstest]
#[tokio::test]
async fn las_tablas_no_dependen_del_search_path(#[future(awt)] test_env: &'static TestEnv) {
    use crate::subscription::{create_network, event, payment, with_client};

    let database = format!("pooler_{}", Uuid::now_v7().simple());
    let create = format!("create database {database}");
    with_client(&test_env.pg_connection_string, move |client| {
        client.batch_execute(&create).expect("crear la base");
    })
    .await;
    let url = test_env
        .pg_connection_string
        .replacen("/postgres?", &format!("/{database}?"), 1);
    clickcare::infrastructure::migration::run(&url)
        .await
        .expect("migrar");
    // El valor del rol en esta base prevalece sobre el `ALTER DATABASE` de V14.
    let stale = format!(
        "alter role current_user in database {database} \
         set search_path to identity, administration, public"
    );
    with_client(&url, move |client| {
        client.batch_execute(&stale).expect("search_path anterior");
    })
    .await;

    let env = TestEnv {
        grpc_addr: String::new(),
        pg_connection_string: url.clone(),
    };
    let operator = add_operator(&env).await;
    cli(
        &env,
        OperatorCommand::Disable {
            email: operator.email,
        },
    )
    .await
    .expect("desactivar");

    let network_id = create_network(&url).await;
    let repositories = ::subscription::infrastructure::config::repositories(&url)
        .await
        .expect("repositorios");
    let subscriptions = repositories
        .subscriptions
        .find_by_networks(&[network_id])
        .await
        .expect("suscripciones");
    assert_eq!(subscriptions.len(), 1);
    let registered = payment(network_id, "pooler");
    repositories
        .payments
        .insert(&registered, &event())
        .await
        .expect("registrar");
    assert_eq!(
        repositories
            .payments
            .find_by_id(&registered.id)
            .await
            .expect("leer"),
        Some(registered.clone())
    );
    assert_eq!(
        repositories
            .payments
            .list_by_networks(&[network_id])
            .await
            .expect("listar"),
        vec![registered]
    );

    with_client(&test_env.pg_connection_string, move |client| {
        client
            .batch_execute(&format!("drop database {database} with (force)"))
            .expect("borrar la base");
    })
    .await;
}
