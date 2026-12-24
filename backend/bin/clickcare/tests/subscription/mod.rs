//! V14 y repositorios de `crates/subscription` contra Postgres.

use crate::{TestEnv, test_env};
use ::subscription::domain::calendar::Date;
use ::subscription::domain::error::SubscriptionError;
use ::subscription::domain::payment::{NewPayment, Payment, PaymentMethod};
use ::subscription::domain::plan::Plan;
use ::subscription::infrastructure::config::{Repositories, repositories};
use app_core::domain::audit::{AuditActor, AuditEvent};
use postgres::{Client, NoTls};
use rstest::rstest;
use uuid::Uuid;

pub fn event() -> AuditEvent {
    AuditEvent::new(AuditActor::CommandLine, "TEST")
}

/// Ejecuta `work` con un cliente síncrono en su propio hilo.
pub async fn with_client<T: Send + 'static>(
    url: &str,
    work: impl FnOnce(&mut Client) -> T + Send + 'static,
) -> T {
    let url = url.to_string();
    tokio::task::spawn_blocking(move || work(&mut Client::connect(&url, NoTls).expect("conexión")))
        .await
        .expect("tarea")
}

pub async fn create_network(url: &str) -> Uuid {
    let network_id = Uuid::now_v7();
    with_client(url, move |client| {
        client
            .execute(
                "insert into administration.clinical_network (id, name) values ($1, 'Red')",
                &[&network_id],
            )
            .expect("crear la red");
    })
    .await;
    network_id
}

async fn connect(env: &TestEnv) -> Repositories {
    repositories(&env.pg_connection_string)
        .await
        .expect("repositorios")
}

fn date(text: &str) -> Date {
    text.parse().expect("fecha")
}

pub fn payment(network_id: Uuid, reference: &str) -> Payment {
    Payment::register(NewPayment {
        network_id,
        amount_cents: 9_900,
        method: PaymentMethod::Yape,
        reference: reference.to_string(),
        paid_on: date("2026-12-24"),
        period_start: date("2026-12-24"),
        period_end: date("2027-01-23"),
        registered_by: Uuid::now_v7(),
    })
    .expect("pago válido")
}

#[rstest]
#[tokio::test]
async fn v14_da_90_dias_a_las_redes_existentes(#[future(awt)] test_env: &'static TestEnv) {
    let database = format!("subscription_{}", Uuid::now_v7().simple());
    let create = format!("create database {database}");
    with_client(&test_env.pg_connection_string, move |client| {
        client.batch_execute(&create).expect("crear la base");
    })
    .await;
    let url = test_env
        .pg_connection_string
        .replacen("/postgres?", &format!("/{database}?"), 1);
    clickcare::infrastructure::migration::run_until(&url, Some(13))
        .await
        .expect("migrar hasta V13");

    let (with_owner, without_owner) = (Uuid::now_v7(), Uuid::now_v7());
    let (first_clinic, second_clinic) = (Uuid::now_v7(), Uuid::now_v7());
    let (owner, doctor, other_doctor, pending) = (
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
        Uuid::now_v7(),
    );
    let mut seed = format!(
        "insert into administration.clinical_network (id, name, owner_user_id)
           values ('{with_owner}', 'Con dueño', '{owner}'), ('{without_owner}', 'Legada', null);
         insert into administration.organization (id, network_id, subdomain, name, owner_user_id)
           values ('{first_clinic}', '{with_owner}', 'uno', 'Uno', '{owner}'),
                  ('{second_clinic}', '{with_owner}', 'dos', 'Dos', '{owner}');"
    );
    // Un médico en dos clínicas cuenta una vez; el pendiente no cuenta.
    for (clinic, user, status) in [
        (first_clinic, doctor, "ACTIVE"),
        (second_clinic, doctor, "ACTIVE"),
        (second_clinic, other_doctor, "ACTIVE"),
        (first_clinic, pending, "PENDING"),
    ] {
        seed.push_str(&format!(
            "insert into administration.membership (id, organization_id, user_id, role, status)
               values ('{}', '{clinic}', '{user}', 'PRACTITIONER', '{status}');",
            Uuid::now_v7()
        ));
    }
    with_client(&url, move |client| {
        client.batch_execute(&seed).expect("datos previos");
    })
    .await;
    clickcare::infrastructure::migration::run(&url)
        .await
        .expect("migrar el resto");

    let mut found = with_client(&url, |client| {
        client
            .query(
                "select network_id, plan, contracted_practitioners,
                        courtesy_through - (now() at time zone 'America/Lima')::date
                 from subscription.network_subscription",
                &[],
            )
            .expect("consulta")
            .into_iter()
            .map(|row| {
                (
                    row.get::<_, Uuid>(0),
                    row.get::<_, String>(1),
                    row.get::<_, i32>(2),
                    row.get::<_, i32>(3),
                )
            })
            .collect::<Vec<_>>()
    })
    .await;
    found.sort();
    let mut expected = vec![
        (with_owner, "AGENDA".to_string(), 2, 90),
        (without_owner, "AGENDA".to_string(), 1, 90),
    ];
    expected.sort();
    assert_eq!(found, expected);

    with_client(&test_env.pg_connection_string, move |client| {
        client
            .batch_execute(&format!("drop database {database} with (force)"))
            .expect("borrar la base");
    })
    .await;
}

#[rstest]
#[tokio::test]
async fn una_red_nueva_nace_gratis_y_puede_cambiar_de_plan(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let network_id = create_network(&test_env.pg_connection_string).await;
    let repositories = connect(test_env).await;
    let created = repositories
        .subscriptions
        .find_by_networks(&[network_id])
        .await
        .expect("consulta")
        .pop()
        .expect("suscripción");
    let mut subscription = created.clone();
    assert_eq!(subscription.plan, Plan::Free);
    assert_eq!(subscription.courtesy_through, None);

    subscription.plan = Plan::Agenda;
    subscription.contracted_practitioners = 3;
    // La base no admite un plan pagado sin cobertura.
    repositories
        .subscriptions
        .update(&created, &subscription, &event())
        .await
        .expect_err("plan pagado sin cobertura");

    subscription.courtesy_through = Some(date("2026-12-31"));
    repositories
        .subscriptions
        .update(&created, &subscription, &event())
        .await
        .expect("guardar");
    assert_eq!(
        repositories
            .subscriptions
            .find_by_networks(&[network_id])
            .await
            .expect("consulta"),
        vec![subscription.clone()]
    );
    // Otro operador partió de la misma lectura: no pisa el cambio.
    assert!(matches!(
        repositories
            .subscriptions
            .update(&created, &subscription, &event())
            .await,
        Err(SubscriptionError::Conflict)
    ));
}

#[rstest]
#[tokio::test]
async fn la_referencia_se_repite_solo_tras_anular(#[future(awt)] test_env: &'static TestEnv) {
    let network_id = create_network(&test_env.pg_connection_string).await;
    let payments = connect(test_env).await.payments;
    let reference = Uuid::now_v7().to_string();

    let mut first = payment(network_id, &reference);
    payments
        .insert(&first, &event())
        .await
        .expect("primer pago");
    assert_eq!(
        payments.find_by_id(&first.id).await.expect("consulta"),
        Some(first.clone())
    );
    assert!(matches!(
        payments
            .insert(&payment(network_id, &reference), &event())
            .await,
        Err(SubscriptionError::DuplicateReference)
    ));

    first
        .void(
            Uuid::now_v7(),
            "Monto equivocado",
            "2026-12-24T12:00:00Z".parse().expect("instante"),
        )
        .expect("anular");
    payments
        .save_void(&first, &event())
        .await
        .expect("guardar anulación");
    // Una anulación concurrente no pisa la primera.
    assert!(matches!(
        payments.save_void(&first, &event()).await,
        Err(SubscriptionError::AlreadyVoided)
    ));

    let second = payment(network_id, &reference);
    payments
        .insert(&second, &event())
        .await
        .expect("pago corregido");
    assert_eq!(
        payments
            .list_by_networks(&[network_id])
            .await
            .expect("lista"),
        vec![second, first]
    );
}

#[rstest]
#[tokio::test]
async fn la_base_rechaza_un_periodo_invertido(#[future(awt)] test_env: &'static TestEnv) {
    let payments = connect(test_env).await.payments;
    let mut inverted = payment(Uuid::now_v7(), &Uuid::now_v7().to_string());
    inverted.period_end = date("2026-12-23");
    let error = payments
        .insert(&inverted, &event())
        .await
        .expect_err("rechazo");
    assert!(error.to_string().contains("ck_payment_period"), "{error}");
}

#[rstest]
#[tokio::test]
async fn consumir_citas_respeta_el_tope_con_reservas_simultaneas(
    #[future(awt)] test_env: &'static TestEnv,
) {
    let network_id = Uuid::now_v7();
    let consume = |limit: Option<i32>| {
        with_client(&test_env.pg_connection_string, move |client| {
            client
                .query_one(
                    "select subscription.consume_appointment($1, '2026-12-01', $2)",
                    &[&network_id, &limit],
                )
                .expect("consumir")
                .get::<_, bool>(0)
        })
    };
    assert!(!consume(Some(0)).await);
    assert!(consume(Some(2)).await);
    let (one, other) = tokio::join!(consume(Some(2)), consume(Some(2)));
    assert!(one ^ other, "solo una reserva entra: {one} {other}");
    assert!(consume(None).await, "sin tope siempre cuenta");
}

#[rstest]
#[case::update("update platform.audit_event set operation = 'X'")]
#[case::delete("delete from platform.audit_event")]
#[case::truncate("truncate platform.audit_event")]
#[tokio::test]
async fn la_auditoria_solo_admite_inserciones(
    #[future(awt)] test_env: &'static TestEnv,
    #[case] statement: &'static str,
) {
    let id = Uuid::now_v7();
    let (error, remaining) = with_client(&test_env.pg_connection_string, move |client| {
        client
            .execute(
                "insert into platform.audit_event (id, actor_type, operation)
                 values ($1, 'CLI', 'TEST')",
                &[&id],
            )
            .expect("insertar");
        let error = client.batch_execute(statement).expect_err("rechazo");
        let remaining: i64 = client
            .query_one(
                "select count(*) from platform.audit_event where id = $1 and operation = 'TEST'",
                &[&id],
            )
            .expect("consulta")
            .get(0);
        (
            error
                .as_db_error()
                .map(|error| error.message().to_string())
                .unwrap_or_default(),
            remaining,
        )
    })
    .await;
    assert!(error.contains("solo admite inserciones"), "{error}");
    assert_eq!(remaining, 1);
}
