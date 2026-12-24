//! Clínicas, planes y pagos que administra un operador.

use super::{add_operator, config, grpc_sign_in, list_audit};
use crate::subscription::with_client;
use crate::support::{Account, authed, sign_up};
use crate::{TestEnv, test_env};
use ::platform::domain::error::PlatformError;
use ::platform::domain::operator::Operator;
use ::subscription::domain::error::SubscriptionError;
use ::subscription::domain::payment as domain_payment;
use clickcare::infrastructure::grpc::clinic_api_client::ClinicApiClient;
use clickcare::infrastructure::grpc::platform_admin_api_client::PlatformAdminApiClient;
use clickcare::infrastructure::grpc::*;
use jiff::{Timestamp, ToSpan, civil::Date};
use rstest::rstest;
use tonic::Code;
use tonic::transport::Channel;
use uuid::Uuid;

/// Operador con sesión y una clínica nueva, creada por su dueño.
struct World {
    env: &'static TestEnv,
    admin: PlatformAdminApiClient<Channel>,
    token: String,
    owner: Account,
    clinic_id: Uuid,
    network_id: Uuid,
    subdomain: String,
}

async fn world(env: &'static TestEnv) -> World {
    let operator = add_operator(env).await;
    let token = grpc_sign_in(
        env,
        operator.id_token(true),
        operator.code_at(Timestamp::now()),
    )
    .await
    .expect("ingreso")
    .access_token;
    let owner = sign_up(env, "Dueno", SignUpIntent::IntentClinicOwner).await;
    let subdomain = format!("c-{}", owner.user_id.simple());
    ClinicApiClient::connect(env.grpc_addr.clone())
        .await
        .expect("conexión")
        .create_clinic(authed(
            CreateClinicRequest {
                name: format!("Clínica {subdomain}"),
                subdomain: subdomain.clone(),
                given_name: "Dueño".into(),
                ..Default::default()
            },
            &owner.access_token,
        ))
        .await
        .expect("crear la clínica");
    let link = subdomain.clone();
    let (clinic_id, network_id) = with_client(&env.pg_connection_string, move |client| {
        let row = client
            .query_one(
                "select id, network_id from administration.organization where subdomain = $1",
                &[&link],
            )
            .expect("clínica");
        (row.get(0), row.get(1))
    })
    .await;
    World {
        env,
        admin: PlatformAdminApiClient::connect(env.grpc_addr.clone())
            .await
            .expect("conexión"),
        token,
        owner,
        clinic_id,
        network_id,
        subdomain,
    }
}

type Reply<T> = Result<T, tonic::Status>;

impl World {
    async fn sql(&self, statement: String) {
        with_client(&self.env.pg_connection_string, move |client| {
            client.batch_execute(&statement).expect("SQL");
        })
        .await;
    }

    async fn search(&mut self, text: &str) -> Vec<AdminClinic> {
        let request = SearchClinicsRequest {
            text: text.to_string(),
            ..Default::default()
        };
        self.admin
            .search_clinics(authed(request, &self.token))
            .await
            .expect("búsqueda")
            .into_inner()
            .clinics
    }

    async fn detail(&mut self) -> AdminClinicDetail {
        let request = AdminClinicRequest {
            organization_id: self.clinic_id.to_string(),
        };
        self.admin
            .get_clinic(authed(request, &self.token))
            .await
            .expect("detalle")
            .into_inner()
    }

    async fn status(&mut self) -> ClinicStatus {
        self.detail().await.clinic.expect("clínica").status()
    }

    fn change(&self, reason: &str) -> tonic::Request<ClinicChangeRequest> {
        authed(
            ClinicChangeRequest {
                organization_id: self.clinic_id.to_string(),
                reason: reason.to_string(),
            },
            &self.token,
        )
    }

    async fn suspend(&mut self, reason: &str) -> Reply<AdminClinicDetail> {
        let request = self.change(reason);
        self.admin
            .suspend_clinic(request)
            .await
            .map(|response| response.into_inner())
    }

    async fn reactivate(&mut self, reason: &str) -> Reply<AdminClinicDetail> {
        let request = self.change(reason);
        self.admin
            .reactivate_clinic(request)
            .await
            .map(|response| response.into_inner())
    }

    async fn set_domain(&mut self, domain: &str) -> Reply<AdminClinicDetail> {
        let request = SetClinicDomainRequest {
            organization_id: self.clinic_id.to_string(),
            domain: domain.to_string(),
            reason: "Lo pidió el dueño".to_string(),
        };
        self.admin
            .set_clinic_domain(authed(request, &self.token))
            .await
            .map(|response| response.into_inner())
    }

    async fn change_plan(
        &mut self,
        plan: SubscriptionPlan,
        contracted_practitioners: u32,
        reason: &str,
    ) -> Reply<NetworkSubscriptionInfo> {
        let request = ChangePlanRequest {
            network_id: self.network_id.to_string(),
            plan: plan as i32,
            contracted_practitioners,
            reason: reason.to_string(),
        };
        self.admin
            .change_plan(authed(request, &self.token))
            .await
            .map(|response| response.into_inner())
    }

    /// Pago cuyo periodo va de `from` a `to` días contados desde hoy en Lima.
    async fn pay(&mut self, reference: &str, from: i64, to: i64) -> Reply<NetworkSubscriptionInfo> {
        let request = RegisterPaymentRequest {
            network_id: self.network_id.to_string(),
            amount_cents: 9_900,
            method: PaymentMethod::Yape as i32,
            reference: reference.to_string(),
            paid_on: day(0),
            period_start: day(from),
            period_end: day(to),
        };
        self.admin
            .register_payment(authed(request, &self.token))
            .await
            .map(|response| response.into_inner())
    }

    async fn void(&mut self, payment_id: &str, reason: &str) -> Reply<NetworkSubscriptionInfo> {
        let request = VoidPaymentRequest {
            payment_id: payment_id.to_string(),
            reason: reason.to_string(),
        };
        self.admin
            .void_payment(authed(request, &self.token))
            .await
            .map(|response| response.into_inner())
    }

    /// El dueño cambia el nombre comercial de su clínica.
    async fn owner_configures(&self) -> Reply<ClinicSummary> {
        ClinicApiClient::connect(self.env.grpc_addr.clone())
            .await
            .expect("conexión")
            .update_clinic_setup(authed(
                UpdateClinicSetupRequest {
                    organization_id: self.clinic_id.to_string(),
                    trade_name: Some("Nombre nuevo".into()),
                    ..Default::default()
                },
                &self.owner.access_token,
            ))
            .await
            .map(|response| response.into_inner())
    }

    async fn network_events(&self) -> Vec<AuditEventInfo> {
        let request = ListAuditEventsRequest {
            network_id: Some(self.network_id.to_string()),
            ..Default::default()
        };
        list_audit(self.env, &self.token, request)
            .await
            .expect("auditoría")
    }
}

/// Hoy en Lima más `offset` días.
fn day(offset: i64) -> String {
    let today: Date = ::subscription::domain::calendar::lima_date(Timestamp::now());
    today.checked_add(offset.days()).expect("fecha").to_string()
}

fn code<T: std::fmt::Debug>(reply: Reply<T>) -> Code {
    reply.expect_err("debió rechazarse").code()
}

#[rstest]
#[tokio::test]
async fn el_operador_busca_una_clinica_y_ve_solo_totales(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let mut world = world(test_env).await;
    let tax_id = format!("20{:09}", world.owner.user_id.as_u128() % 1_000_000_000);
    let (clinic, network) = (world.clinic_id, world.network_id);
    let sibling = Uuid::now_v7();
    let doctor = Uuid::now_v7();
    // Dos clínicas de la red comparten un médico. Una cita es del mes pasado.
    let mut seed = format!(
        "update administration.organization set tax_id = '{tax_id}' where id = '{clinic}';
         insert into administration.organization (id, network_id, subdomain, name, owner_user_id)
           values ('{sibling}', '{network}', 's-{}', 'Hermana', '{}');",
        sibling.simple(),
        world.owner.user_id
    );
    for organization in [clinic, sibling] {
        seed.push_str(&format!(
            "insert into administration.membership (id, organization_id, user_id, role, status)
               values ('{}', '{organization}', '{doctor}', 'PRACTITIONER', 'ACTIVE');",
            Uuid::now_v7()
        ));
    }
    for (hour, organization, status, created_at) in [
        (1, clinic, "BOOKED", "now()"),
        (2, clinic, "CANCELLED", "now()"),
        (3, clinic, "BOOKED", "now() - interval '32 days'"),
        (4, sibling, "BOOKED", "now()"),
    ] {
        seed.push_str(&format!(
            "insert into scheduling.appointment (id, network_id, organization_id, \
               practitioner_user_id, patient_id, period, status, booked_by, created_at)
             values ('{}', '{network}', '{organization}', '{doctor}', '{}', \
               tstzrange('2030-01-01 0{hour}:00Z', '2030-01-01 0{hour}:30Z'), '{status}', \
               '{doctor}', {created_at});",
            Uuid::now_v7(),
            Uuid::now_v7()
        ));
    }
    world.sql(seed).await;

    let link = world.subdomain.clone();
    for text in [tax_id.as_str(), link.as_str(), &link.to_uppercase()] {
        let found = world.search(text).await;
        assert_eq!(found.len(), 1, "{text}");
        assert_eq!(found[0].organization_id, clinic.to_string());
        assert_eq!(found[0].status(), ClinicStatus::PendingSetup);
        assert_eq!(found[0].plan(), SubscriptionPlan::Free);
        assert_eq!(found[0].stage(), SubscriptionStage::Current);
    }
    assert!(world.search("no-existe-%").await.is_empty());

    let detail = world.detail().await;
    assert_eq!(
        detail.owner_email.as_deref(),
        Some(world.owner.email.as_str())
    );
    let totals = |active_practitioners, appointments_this_month| {
        Some(ActivityTotals {
            active_practitioners,
            appointments_this_month,
        })
    };
    assert_eq!(detail.clinic_activity, totals(1, 2));
    assert_eq!(detail.network_activity, totals(1, 3));
    assert!(
        detail
            .missing_fields()
            .any(|field| field == ProfileField::ClinicLegalName)
    );
    assert!(
        !detail
            .missing_fields()
            .any(|field| field == ProfileField::ClinicTaxId)
    );
    assert!(!format!("{detail:?}").contains(&doctor.to_string()));

    let events = world.network_events().await;
    assert_eq!(events[0].operation, "CLINIC_VIEWED");
    assert_eq!(events[0].organization_id, Some(clinic.to_string()));
}

#[rstest]
#[tokio::test]
async fn la_busqueda_se_pagina(#[future(awt)] test_env: &'static TestEnv) {
    let mut world = world(test_env).await;
    let page = |before_id: Option<String>| SearchClinicsRequest {
        text: String::new(),
        before_id,
        limit: 1,
    };
    let token = world.token.clone();
    let mut seen = Vec::new();
    world
        .sql(format!(
            "insert into administration.organization (id, network_id, subdomain, name, owner_user_id)
             values (uuidv7(), '{}', 'p-{}', 'Otra', '{}')",
            world.network_id,
            world.owner.user_id.simple(),
            world.owner.user_id
        ))
        .await;
    for _ in 0..2 {
        let clinics = world
            .admin
            .search_clinics(authed(page(seen.last().cloned()), &token))
            .await
            .expect("página")
            .into_inner()
            .clinics;
        assert_eq!(clinics.len(), 1);
        seen.push(clinics[0].organization_id.clone());
    }
    assert!(seen[1] < seen[0], "{seen:?}");
}

#[rstest]
#[case::pendiente("PENDING_SETUP", ClinicStatus::PendingSetup)]
#[case::activa("ACTIVE", ClinicStatus::Active)]
#[tokio::test]
async fn reactivar_devuelve_la_clinica_a_su_estado(
    #[future(awt)] test_env: &'static TestEnv,
    #[case] initial: &str,
    #[case] expected: ClinicStatus,
) {
    let mut world = world(test_env).await;
    world
        .sql(format!(
            "update administration.organization set status = '{initial}' where id = '{}'",
            world.clinic_id
        ))
        .await;
    assert_eq!(code(world.suspend("  ").await), Code::InvalidArgument);
    assert_eq!(
        code(world.reactivate("Error").await),
        Code::FailedPrecondition
    );
    assert_eq!(world.status().await, expected);
    world
        .owner_configures()
        .await
        .expect("aún puede configurar");

    let suspended = world.suspend("Documentos falsos").await.expect("suspender");
    assert_eq!(
        suspended.clinic.as_ref().expect("clínica").status(),
        ClinicStatus::Suspended
    );
    let suspension = suspended.suspension.expect("suspensión");
    assert_eq!(suspension.reason.as_deref(), Some("Documentos falsos"));
    assert_eq!(suspension.previous_status(), expected);
    assert!(suspension.at.is_some());
    assert_eq!(
        code(world.suspend("Otra vez").await),
        Code::FailedPrecondition
    );
    assert_eq!(
        code(world.owner_configures().await),
        Code::FailedPrecondition
    );

    let restored = world.reactivate("Regularizó").await.expect("reactivar");
    assert_eq!(restored.clinic.expect("clínica").status(), expected);
    assert_eq!(restored.suspension, None);

    let events = world.network_events().await;
    let change = |operation: &str| {
        events
            .iter()
            .find(|event| event.operation == operation)
            .expect("auditado")
    };
    let suspended = change("CLINIC_SUSPENDED");
    assert_eq!(suspended.reason.as_deref(), Some("Documentos falsos"));
    assert_eq!(suspended.before["status"], initial);
    assert_eq!(suspended.after["status"], "SUSPENDED");
    assert_eq!(change("CLINIC_REACTIVATED").after["status"], initial);
}

/// El dueño guarda a partir de una lectura anterior a la suspensión.
#[rstest]
#[tokio::test]
async fn una_edicion_simultanea_no_deshace_la_suspension(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let mut world = world(test_env).await;
    let organizations = clickcare::infrastructure::build_services(
        Some(test_env.pg_connection_string.clone()),
        user::infrastructure::config::DIOverrides::default(),
    )
    .await
    .expect("servicios")
    .administration
    .state
    .organization_repository;
    let stale = organizations
        .find_by_id(&world.clinic_id)
        .await
        .expect("consulta")
        .expect("clínica");
    world.suspend("Revisión").await.expect("suspender");
    organizations
        .update_setup(&stale)
        .await
        .expect_err("lectura anterior");
    assert_eq!(world.status().await, ClinicStatus::Suspended);
}

#[rstest]
#[tokio::test]
async fn un_dominio_es_de_una_sola_clinica(#[future(awt)] test_env: &'static TestEnv) {
    let mut first = world(test_env).await;
    let mut second = world(test_env).await;
    let domain = format!("{}.com", first.subdomain);
    let own = format!("{}.com", second.subdomain);
    let current = |detail: AdminClinicDetail| detail.clinic.expect("clínica").custom_domain;

    let assigned = first
        .set_domain(&format!(" {} ", domain.to_uppercase()))
        .await
        .expect("asignar");
    assert_eq!(current(assigned), Some(domain.clone()));
    second.set_domain(&own).await.expect("asignar");
    assert_eq!(code(second.set_domain(&domain).await), Code::AlreadyExists);
    assert_eq!(
        code(second.set_domain("https://otra.com").await),
        Code::InvalidArgument
    );
    assert_eq!(current(first.detail().await), Some(domain.clone()));
    assert_eq!(current(second.detail().await), Some(own));

    let removed = first.set_domain("").await.expect("quitar");
    assert_eq!(current(removed), None);
    second.set_domain(&domain).await.expect("ya está libre");
}

#[rstest]
#[tokio::test]
async fn pasar_a_un_plan_pagado_empieza_en_gracia(#[future(awt)] test_env: &'static TestEnv) {
    let mut world = world(test_env).await;
    assert_eq!(
        code(world.change_plan(SubscriptionPlan::Agenda, 2, "").await),
        Code::InvalidArgument
    );
    assert_eq!(
        code(
            world
                .change_plan(SubscriptionPlan::Agenda, 0, "Venta")
                .await
        ),
        Code::InvalidArgument
    );
    assert_eq!(
        code(
            world
                .change_plan(SubscriptionPlan::Clinic, 2, "Venta")
                .await
        ),
        Code::FailedPrecondition
    );
    let changed = world
        .change_plan(SubscriptionPlan::Agenda, 2, "Venta")
        .await
        .expect("cambio");
    assert_eq!(changed.plan(), SubscriptionPlan::Agenda);
    assert_eq!(changed.contracted_practitioners, 2);
    assert_eq!(changed.stage(), SubscriptionStage::Grace);
    assert_eq!(changed.covered_through, Some(day(-1)));

    let events = world.network_events().await;
    assert_eq!(events[0].operation, "PLAN_CHANGED");
    assert_eq!(events[0].reason.as_deref(), Some("Venta"));
    assert_eq!(events[0].before["plan"], "FREE");
    assert_eq!(events[0].after["plan"], "AGENDA");
}

#[rstest]
#[tokio::test]
async fn un_pago_recupera_el_servicio_y_se_corrige_anulandolo(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let mut world = world(test_env).await;
    world
        .change_plan(SubscriptionPlan::Agenda, 1, "Venta")
        .await
        .expect("cambio");
    world
        .sql(format!(
            "update subscription.network_subscription set courtesy_through = '{}' \
             where network_id = '{}'",
            day(-61),
            world.network_id
        ))
        .await;
    world.suspend("Revisión").await.expect("suspender");
    let stage = world
        .detail()
        .await
        .subscription
        .expect("suscripción")
        .stage();
    assert_eq!(stage, SubscriptionStage::Terminated);

    // Un pago que terminó hace 20 días no alcanza para estar al día.
    let reference = Uuid::now_v7().to_string();
    let late = world.pay(&reference, -50, -20).await.expect("pago");
    assert_eq!(late.stage(), SubscriptionStage::ReadOnly);
    assert_eq!(
        code(world.pay(&reference, 0, 30).await),
        Code::AlreadyExists
    );
    assert_eq!(code(world.pay("  ", 0, 30).await), Code::InvalidArgument);
    assert_eq!(
        code(world.pay("invertido", 30, 0).await),
        Code::InvalidArgument
    );

    let paid = world
        .pay(&Uuid::now_v7().to_string(), -19, 30)
        .await
        .expect("pago");
    assert_eq!(paid.stage(), SubscriptionStage::Current);
    assert_eq!(paid.covered_through, Some(day(30)));
    // Pagar no levanta la suspensión del operador.
    let detail = world.detail().await;
    assert_eq!(
        detail.clinic.expect("clínica").status(),
        ClinicStatus::Suspended
    );
    assert_eq!(
        detail.subscription.expect("suscripción").stage(),
        SubscriptionStage::Current
    );

    let payment_id = paid.payments[0].id.clone();
    assert_eq!(
        code(world.void(&payment_id, " ").await),
        Code::InvalidArgument
    );
    let voided = world
        .void(&payment_id, "Monto equivocado")
        .await
        .expect("anular");
    assert_eq!(voided.stage(), SubscriptionStage::ReadOnly);
    assert_eq!(voided.covered_through, Some(day(-20)));
    assert_eq!(voided.payments.len(), 2);
    assert_eq!(
        voided.payments[0].void_reason.as_deref(),
        Some("Monto equivocado")
    );
    assert_eq!(
        code(world.void(&payment_id, "Otra vez").await),
        Code::FailedPrecondition
    );

    let events = world.network_events().await;
    let void = events
        .iter()
        .find(|event| event.operation == "PAYMENT_VOIDED")
        .expect("anulación auditada");
    assert_eq!(void.before["covered_through"], day(30));
    assert_eq!(void.after["covered_through"], day(-20));
    let registered = events
        .iter()
        .filter(|event| event.operation == "PAYMENT_REGISTERED")
        .count();
    assert_eq!(registered, 2, "los rechazos no se auditan como pagos");
}

#[rstest]
#[tokio::test]
async fn las_operaciones_exigen_sesion_de_operador_y_datos_existentes(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let mut world = world(test_env).await;
    let clinic_id = world.clinic_id;
    let token = std::mem::replace(&mut world.token, world.owner.access_token.clone());
    assert_eq!(code(world.suspend("Motivo").await), Code::Unauthenticated);
    assert_eq!(code(world.set_domain("a.com").await), Code::Unauthenticated);
    assert_eq!(code(world.pay("x", 0, 1).await), Code::Unauthenticated);
    assert_eq!(
        code(
            world
                .change_plan(SubscriptionPlan::Agenda, 1, "Motivo")
                .await
        ),
        Code::Unauthenticated
    );
    assert_eq!(
        code(world.void(&clinic_id.to_string(), "Motivo").await),
        Code::Unauthenticated
    );

    world.token = token;
    world.clinic_id = Uuid::now_v7();
    world.network_id = Uuid::now_v7();
    assert_eq!(code(world.suspend("Motivo").await), Code::NotFound);
    assert_eq!(code(world.pay("x", 0, 1).await), Code::NotFound);
    assert_eq!(
        code(
            world
                .change_plan(SubscriptionPlan::Agenda, 1, "Motivo")
                .await
        ),
        Code::NotFound
    );
    assert_eq!(
        code(world.void(&clinic_id.to_string(), "Motivo").await),
        Code::NotFound
    );
}

/// Si el evento no se puede guardar, ningún cambio de clínica, plan ni pago queda.
#[rstest]
#[tokio::test]
async fn sin_auditoria_no_cambian_clinicas_planes_ni_pagos(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let database = format!("clinics_{}", Uuid::now_v7().simple());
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
    let (network_id, clinic_id, payment_id) = (Uuid::now_v7(), Uuid::now_v7(), Uuid::now_v7());
    with_client(&url, move |client| {
        client
            .batch_execute(&format!(
                "insert into administration.clinical_network (id, name)
                   values ('{network_id}', 'Red');
                 insert into administration.organization
                   (id, network_id, subdomain, name, owner_user_id, status)
                   values ('{clinic_id}', '{network_id}', 'uno', 'Uno', uuidv7(), 'ACTIVE');
                 insert into subscription.payment (id, network_id, amount_cents, method,
                   reference, paid_on, period_start, period_end, registered_by)
                   values ('{payment_id}', '{network_id}', 100, 'YAPE', 'r1', now(), now(), now(),
                           uuidv7());
                 alter table platform.audit_event add constraint ck_broken check (false);"
            ))
            .expect("datos");
    })
    .await;
    let services = clickcare::infrastructure::build_services(
        Some(url.clone()),
        user::infrastructure::config::DIOverrides::default(),
    )
    .await
    .expect("servicios");
    let api = clickcare::infrastructure::build_platform(&url, &config(), services.platform_ports)
        .await
        .expect("plataforma")
        .admin_api;
    let operator = Operator {
        role: platform::domain::operator::OperatorRole::Admin,
        id: Uuid::now_v7(),
        email: "ana@example.com".into(),
        google_sub: None,
        encrypted_secret: vec![],
        last_step: None,
        active: true,
    };
    let now = Timestamp::now();
    let today: Date = day(0).parse().expect("fecha");

    for result in [
        api.clinics.suspend(&operator, &clinic_id, "Motivo").await,
        api.clinics
            .set_domain(&operator, &clinic_id, "uno.com", "Motivo")
            .await,
        // Sin registro tampoco hay consulta.
        api.clinics
            .detail(&operator, &clinic_id, now)
            .await
            .map(|_| ()),
    ] {
        assert!(
            matches!(result, Err(PlatformError::Unknown(_))),
            "{result:?}"
        );
    }
    for result in [
        api.subscriptions
            .change_plan(
                operator.id,
                &::subscription::application::subscription_usecase::PlanChange {
                    network_id,
                    plan: ::subscription::domain::plan::Plan::Agenda,
                    contracted_practitioners: 3,
                    reason: "Motivo".into(),
                },
                now,
            )
            .await,
        api.subscriptions
            .register_payment(
                domain_payment::NewPayment {
                    network_id,
                    amount_cents: 100,
                    method: domain_payment::PaymentMethod::Yape,
                    reference: "r2".into(),
                    paid_on: today,
                    period_start: today,
                    period_end: today,
                    registered_by: operator.id,
                },
                now,
            )
            .await,
        api.subscriptions
            .void_payment(operator.id, &payment_id, "Motivo", now)
            .await
            .map(|_| ()),
    ] {
        assert!(
            matches!(result, Err(SubscriptionError::Unknown(_))),
            "{result:?}"
        );
    }

    let unchanged: bool = with_client(&url, move |client| {
        client
            .query_one(
                "select o.status = 'ACTIVE' and o.custom_domain is null and s.plan = 'FREE'
                   and (select count(*) from subscription.payment) = 1
                   and (select count(*) from subscription.payment where voided_at is null) = 1
                 from administration.organization o
                 join subscription.network_subscription s on s.network_id = o.network_id",
                &[],
            )
            .expect("consulta")
            .get(0)
    })
    .await;
    assert!(unchanged);
    with_client(&test_env.pg_connection_string, move |client| {
        client
            .batch_execute(&format!("drop database {database} with (force)"))
            .expect("borrar la base");
    })
    .await;
}
