use crate::infrastructure::grpc::FILE_DESCRIPTOR_SET;
use crate::infrastructure::grpc::access::{AccessContextBuilder, Authenticator};
use crate::infrastructure::grpc::clinic_api_impl::ClinicApiImpl;
use crate::infrastructure::grpc::clinic_api_server::ClinicApiServer;
use crate::infrastructure::grpc::clinic_subscription_api_server::ClinicSubscriptionApiServer;
use crate::infrastructure::grpc::patient_api_impl::PatientApiImpl;
use crate::infrastructure::grpc::patient_api_server::PatientApiServer;
use crate::infrastructure::grpc::platform_admin_api_server::PlatformAdminApiServer;
use crate::infrastructure::grpc::platform_api_impl::{
    ClinicSubscriptionApiImpl, GoogleAccountVerifierAdapter, PlatformAdminApiImpl,
    PlatformAuthApiImpl, SupportAccessApiImpl,
};
use crate::infrastructure::grpc::platform_auth_api_server::PlatformAuthApiServer;
use crate::infrastructure::grpc::public_scheduling_api_server::PublicSchedulingApiServer;
use crate::infrastructure::grpc::scheduling_api_impl::{
    PublicSchedulingApiImpl, SchedulingApiImpl,
};
use crate::infrastructure::grpc::scheduling_api_server::SchedulingApiServer;
use crate::infrastructure::grpc::subdomain_resolver::SubdomainResolver;
use crate::infrastructure::grpc::support_access_api_server::SupportAccessApiServer;
use crate::infrastructure::grpc::user_api_impl::UserApiImpl;
use crate::infrastructure::grpc::user_api_server::UserApiServer;
use crate::infrastructure::scheduling as scheduling_adapters;
use ::platform::application::integration::ClinicAdministration;
use ::platform::domain::error::PlatformError;
use ::platform::infrastructure::config::PlatformConfig;
use administration::infrastructure::config as administration_di;
use apalis_board::axum::framework::{ApiBuilder, RegisterRoute};
use app_core::domain::error::ClickCareError;
use std::sync::Arc;
use tonic_web::GrpcWebLayer;
use tracing::info;
use user::application::integration::service::token_service::TokenService;

pub mod export;
pub mod independent;
pub mod cli;
pub mod grpc;
pub mod http;
pub mod log;
pub mod migration;
pub mod operator_cli;
pub mod platform;
pub mod scheduling;

/// Inicia el servidor gRPC y gRPC-Web de ClickCare junto con los workers de eventos en segundo plano.
///
/// Antes de construir las dependencias aplica las migraciones pendientes del esquema
/// (ver [`migration`]), así que la base queda al día en cada arranque.
///
/// # Parámetros
/// - `database_url`: Cadena de conexión a la base de datos PostgreSQL (ej. `"postgres://user:pass@localhost:5432"`).
/// - `enable_administration_worker`: Si es `true`, ejecuta el worker de administración para procesar eventos en segundo plano.
pub async fn start_server(
    database_url: Option<String>,
    enable_administration_worker: bool,
) -> Result<(), ClickCareError> {
    let http_config = http::HttpConfig::from_env()?;
    let platform_config = platform_config()?;

    let reflection_server_v1alpha = tonic_reflection::server::Builder::configure()
        .register_encoded_file_descriptor_set(FILE_DESCRIPTOR_SET)
        .build_v1alpha()
        .expect("Could not build server");

    let reflection_server_v1 = tonic_reflection::server::Builder::configure()
        .register_encoded_file_descriptor_set(FILE_DESCRIPTOR_SET)
        .build_v1()
        .expect("Could not build server");

    match database_url
        .clone()
        .or_else(|| std::env::var("DATABASE_URL").ok())
        .or_else(|| std::env::var("PG_URL").ok())
    {
        Some(url) => migration::run(&url).await?,
        None => tracing::warn!("Sin DATABASE_URL ni PG_URL: se omiten las migraciones del esquema"),
    }

    let platform_url = resolve_database_url(database_url.clone());
    let services = build_services(
        database_url,
        user::infrastructure::config::DIOverrides::default(),
    )
    .await?;
    let notice_url = platform_url.clone();
    let notice_users = Arc::clone(&services.user_repository);
    let administration = services.administration;
    let authenticator = services.authenticator;
    let patient_service_server =
        PatientApiServer::with_interceptor(services.patient_api, authenticator.interceptor());
    let user_service_server = UserApiServer::new(services.user_api);
    let clinic_service_server =
        ClinicApiServer::with_interceptor(services.clinic_api, authenticator.interceptor());
    let scheduling_service_server =
        SchedulingApiServer::with_interceptor(services.scheduling.api, authenticator.interceptor());
    let public_scheduling_server = PublicSchedulingApiServer::new(services.scheduling.public_api);
    let reminders = services.scheduling.reminders;
    let reminder_storage = services.scheduling.reminder_storage;

    let queue_board_api: axum::Router = ApiBuilder::new(axum::Router::<()>::new())
        .register(administration.storage())
        .register(reminder_storage.clone())
        .build();

    let mut routes = tonic::service::Routes::default()
        .add_service(patient_service_server)
        .add_service(user_service_server)
        .add_service(clinic_service_server)
        .add_service(scheduling_service_server)
        .add_service(public_scheduling_server)
        .add_service(reflection_server_v1alpha)
        .add_service(reflection_server_v1);
    match platform_config {
        Some(config) => {
            let platform = build_platform(&platform_url, &config, services.platform_ports).await?;
            routes = routes
                .add_service(PlatformAuthApiServer::new(platform.auth_api))
                .add_service(PlatformAdminApiServer::new(platform.admin_api))
                .add_service(SupportAccessApiServer::with_interceptor(
                    platform.support_api,
                    authenticator.interceptor(),
                ))
                .add_service(ClinicSubscriptionApiServer::with_interceptor(
                    platform.subscription_api,
                    authenticator.interceptor(),
                ));
        }
        None => info!(
            "APIs de plataforma deshabilitadas: define PLATFORM_SESSION_SECRET y PLATFORM_TOTP_KEY \
             para publicarlas"
        ),
    }
    let grpc_router: axum::Router = routes.into_axum_router().layer(GrpcWebLayer::new());

    let app = http::build_app(grpc_router, queue_board_api, &http_config);

    let listener = tokio::net::TcpListener::bind(http_config.addr)
        .await
        .map_err(|e| {
            ClickCareError::generic(format!(
                "Error al enlazar la direccion del servidor {}: {e}",
                http_config.addr
            ))
        })?;
    info!(addr = %http_config.addr, "Servidor escuchando");

    let server = axum::serve(listener, app).with_graceful_shutdown(shutdown_signal());

    if enable_administration_worker {
        run_subscription_notices(Some(notice_url), notice_users).await?;
        info!("Iniciando servidor gRPC/Web y worker de administración...");
        tokio::select! {
            result = server => result
                .map_err(|e| ClickCareError::generic(format!("Error al iniciar el servidor: {}", e)))?,
            result = administration.run_worker() => result?,
            result = SchedulingServices::run_reminders(reminders, reminder_storage) => result?,
        }
    } else {
        info!("Iniciando servidor gRPC/Web (worker de administración deshabilitado)...");
        server
            .await
            .map_err(|e| ClickCareError::generic(format!("Error al iniciar el servidor: {}", e)))?;
    }

    Ok(())
}

/// URL de la base: el argumento, `DATABASE_URL`, `PG_URL` o el valor local por defecto.
fn resolve_database_url(database_url: Option<String>) -> String {
    database_url
        .or_else(|| std::env::var("DATABASE_URL").ok())
        .or_else(|| std::env::var("PG_URL").ok())
        .unwrap_or_else(|| "postgres://user:password@localhost:5432".to_string())
}

fn platform_config() -> Result<Option<PlatformConfig>, ClickCareError> {
    PlatformConfig::from_env().map_err(|error| ClickCareError::generic(error.to_string()))
}

/// Ejecuta `clickcare operator …` contra la base del entorno. No aplica migraciones: el
/// servidor debe haber arrancado antes con esta versión.
pub async fn run_operator_command(command: cli::OperatorCommand) -> Result<(), PlatformError> {
    let config = PlatformConfig::from_env()?.ok_or_else(|| {
        ClickCareError::generic("Define PLATFORM_SESSION_SECRET y PLATFORM_TOTP_KEY")
    })?;
    let database_url = resolve_database_url(None);
    operator_cli::run(command, &database_url, &config, &mut std::io::stdout()).await
}

/// Lo que `platform` necesita de los demás contextos.
pub struct PlatformPorts {
    pub support: Arc<dyn ::platform::application::integration::SupportClinic>,
    pub access: Arc<AccessContextBuilder>,
    pub subdomains: Arc<SubdomainResolver>,
    /// Verificador de Google, compartido con el ingreso de las cuentas.
    pub token_service: Arc<dyn TokenService>,
    pub clinics: Arc<dyn ClinicAdministration>,
}

/// APIs de los operadores de la plataforma.
pub struct PlatformServices {
    pub auth_api: PlatformAuthApiImpl,
    pub admin_api: PlatformAdminApiImpl,
    pub support_api: SupportAccessApiImpl,
    pub subscription_api: ClinicSubscriptionApiImpl,
}

/// Arma las APIs de plataforma sobre los puertos de los demás contextos.
pub async fn build_platform(
    database_url: &str,
    config: &PlatformConfig,
    ports: PlatformPorts,
) -> Result<PlatformServices, ClickCareError> {
    let di = ::platform::infrastructure::config::new(
        database_url,
        config,
        Arc::new(GoogleAccountVerifierAdapter {
            token_service: ports.token_service,
        }),
        Arc::clone(&ports.clinics),
        ports.support,
    )
    .await
    .map_err(|error| ClickCareError::generic(error.to_string()))?;
    let subscriptions = subscription::infrastructure::config::use_cases(database_url)
        .await
        .map_err(|error| ClickCareError::generic(error.to_string()))?;
    let subscriptions = Arc::new(subscriptions);
    Ok(PlatformServices {
        subscription_api: ClinicSubscriptionApiImpl {
            subscriptions: Arc::clone(&subscriptions),
            clinics: ports.clinics,
            access: Arc::clone(&ports.access),
        },
        support_api: SupportAccessApiImpl {
            support: Arc::clone(&di.support),
            access: ports.access,
        },
        auth_api: PlatformAuthApiImpl {
            sign_in: Arc::clone(&di.sign_in),
        },
        admin_api: PlatformAdminApiImpl {
            sign_in: di.sign_in,
            audit: di.audit,
            clinics: di.clinics,
            subscriptions,
            subdomains: ports.subdomains,
            support: di.support,
        },
    })
}

/// Cada hora envía al dueño el aviso de vencimiento que corresponda. Sin `SMTP_HOST` no
/// hace nada: los avisos quedan pendientes hasta que haya correo.
pub async fn run_subscription_notices(
    database_url: Option<String>,
    users: Arc<dyn ::user::domain::user::user_repository::UserRepository>,
) -> Result<(), ClickCareError> {
    let Some(mail) = scheduling_adapters::SmtpNotificationSender::from_env()? else {
        tracing::info!("Sin SMTP_HOST: no se envían avisos de vencimiento");
        return Ok(());
    };
    let url = resolve_database_url(database_url);
    let generic = |error: ::subscription::domain::error::SubscriptionError| {
        ClickCareError::generic(error.to_string())
    };
    let notices = ::subscription::application::notice_usecase::NoticeUseCases {
        subscriptions: Arc::new(
            ::subscription::infrastructure::config::use_cases(&url)
                .await
                .map_err(generic)?,
        ),
        notices: ::subscription::infrastructure::config::notice_repository(&url)
            .await
            .map_err(generic)?,
        mailer: Arc::new(platform::NoticeMailAdapter {
            users,
            mail: Arc::new(mail),
        }),
    };
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(3600));
        loop {
            interval.tick().await;
            if let Err(error) = notices.send_due(jiff::Timestamp::now()).await {
                tracing::warn!("Envío de avisos de vencimiento fallido: {error}");
            }
        }
    });
    Ok(())
}

/// Agenda: sus APIs, el worker de recordatorios y su cola.
pub struct SchedulingServices {
    pub public_api: PublicSchedulingApiImpl,
    pub api: SchedulingApiImpl,
    pub reminders: Arc<::scheduling::application::reminder_usecase::ReminderUseCases>,
    pub reminder_storage:
        apalis_postgres::PostgresStorage<::scheduling::infrastructure::worker::ReminderDue>,
}

impl SchedulingServices {
    /// Corre el worker de recordatorios y, cada minuto, el barrido que reencola los
    /// vencidos y reenvía los que quedaron colgados (antes repetido que perdido).
    pub async fn run_reminders(
        reminders: Arc<::scheduling::application::reminder_usecase::ReminderUseCases>,
        storage: apalis_postgres::PostgresStorage<
            ::scheduling::infrastructure::worker::ReminderDue,
        >,
    ) -> Result<(), ClickCareError> {
        let sweeper = Arc::clone(&reminders);
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
            loop {
                interval.tick().await;
                if let Err(error) = sweeper.sweep().await {
                    tracing::warn!("Barrido de recordatorios fallido: {error}");
                }
            }
        });
        ::scheduling::infrastructure::worker::run_reminder_worker(storage, reminders).await
    }
}

/// Parámetros de la agenda desde el entorno.
fn scheduling_config() -> ::scheduling::application::state::SchedulingConfig {
    let mut config = ::scheduling::application::state::SchedulingConfig::default();
    let read = |name: &str| {
        std::env::var(name)
            .ok()
            .and_then(|v| v.trim().parse::<i64>().ok())
    };
    if let Some(hours) = read("REMINDER_LEAD_HOURS") {
        config.reminder_lead_hours = hours.max(0);
    }
    if let Some(attempts) = read("REMINDER_MAX_ATTEMPTS") {
        config.reminder_max_attempts = i16::try_from(attempts.max(1)).unwrap_or(3);
    }
    if let Some(minutes) = read("REMINDER_SENDING_TIMEOUT") {
        config.reminder_sending_timeout_minutes = minutes.max(1);
    }
    config
}

/// Servicios gRPC ya cableados, compartidos por el servidor y el arnés de pruebas.
pub struct Services {
    pub user_repository: Arc<dyn ::user::domain::user::user_repository::UserRepository>,
    pub scheduling: SchedulingServices,
    pub administration: administration_di::DI,
    pub authenticator: Authenticator,
    pub platform_ports: PlatformPorts,
    pub user_api: UserApiImpl,
    pub clinic_api: ClinicApiImpl,
    pub patient_api: PatientApiImpl,
}

/// Arma las dependencias de los contextos acotados y las APIs gRPC.
///
/// `user_overrides` permite a las pruebas sustituir el verificador de Google y la clave
/// de sesión.
pub async fn build_services(
    database_url: Option<String>,
    user_overrides: user::infrastructure::config::DIOverrides,
) -> Result<Services, ClickCareError> {
    let resolved_url = resolve_database_url(database_url.clone());
    let user_di = user::infrastructure::config::new_with_overrides(
        user::infrastructure::config::DBType::Postgres(database_url.clone()),
        user_overrides,
    )
    .await?;
    // `Person.link` es del contexto `user`; administración lo usa por su puerto.
    let administration = administration_di::new(
        administration_di::DBType::Postgres(database_url),
        Arc::clone(&user_di.person_links),
    )
    .await?;
    let subdomain_resolver = Arc::new(SubdomainResolver::new(Arc::clone(
        &administration.state.organization_repository,
    )));

    let authenticator = Authenticator::new(Arc::clone(&user_di.session_service));
    let access = Arc::new(AccessContextBuilder::new(
        Arc::clone(&user_di.user_repository),
        Arc::clone(&administration.membership_use_cases),
        Arc::new(
            subscription::infrastructure::config::use_cases(&resolved_url)
                .await
                .map_err(|error| ClickCareError::generic(error.to_string()))?,
        ),
    ));

    let user_api = UserApiImpl::new(
        &user_di,
        authenticator.clone(),
        Arc::clone(&access),
        Arc::clone(&administration.membership_use_cases),
        Arc::clone(&administration.root_organization_use_case),
        Arc::clone(&subdomain_resolver),
    );
    let clinic_api = ClinicApiImpl::new(
        Arc::clone(&administration.create_clinic_use_case),
        Arc::clone(&administration.membership_use_cases),
        Arc::clone(&access),
        Arc::clone(&user_di.user_repository),
        Arc::new(export::ClinicExporter::connect(&resolved_url).await?),
        Arc::clone(&administration.invitation_use_cases),
        independent::IndependentClinics {
            users: Arc::clone(&user_di.user_repository),
            organizations: Arc::clone(&administration.state.organization_repository),
            root_organizations: Arc::clone(&administration.root_organization_use_case),
            create_clinic: Arc::clone(&administration.create_clinic_use_case),
            person_links: Arc::clone(&user_di.person_links),
            memberships: Arc::clone(&administration.membership_use_cases),
        },
    );
    let patient_api = PatientApiImpl::new(
        Arc::clone(&administration.state.patient_repository),
        Arc::new(
            administration::application::patient_usecase::PatientUseCases::new(
                administration.state.clone(),
            ),
        ),
        Arc::clone(&administration.membership_use_cases),
        Arc::clone(&access),
        Arc::clone(&subdomain_resolver),
    );

    let (scheduling, usage) =
        build_scheduling(&resolved_url, &administration, &user_di, &access).await?;
    let platform_ports = PlatformPorts {
        subdomains: Arc::clone(&subdomain_resolver),
        access: Arc::clone(&access),
        support: {
            let repositories = ::scheduling::infrastructure::config::repositories(&resolved_url)
                .await
                .map_err(|error| ClickCareError::generic(error.to_string()))?;
            Arc::new(platform::SupportClinicAdapter {
                schedules: repositories.schedules,
                appointments: repositories.appointments,
                users: Arc::clone(&user_di.user_repository),
                mail: scheduling_adapters::SmtpNotificationSender::from_env()?.map(Arc::new),
            })
        },
        token_service: Arc::clone(&user_di.token_service),
        clinics: Arc::new(platform::ClinicAdministrationAdapter {
            clinics: Arc::clone(&administration.clinic_operations),
            users: Arc::clone(&user_di.user_repository),
            memberships: Arc::clone(&administration.state.membership_repository),
            usage,
            root_organizations: Arc::clone(&administration.root_organization_use_case),
            create_clinic: Arc::clone(&administration.create_clinic_use_case),
        }),
    };

    Ok(Services {
        user_repository: Arc::clone(&user_di.user_repository),
        scheduling,
        administration,
        authenticator,
        platform_ports,
        user_api,
        clinic_api,
        patient_api,
    })
}

/// Arma la agenda: sus repositorios, la cola de recordatorios y los adaptadores de sus
/// puertos sobre `administration` y `user`. Devuelve también el conteo de citas.
async fn build_scheduling(
    resolved_url: &str,
    administration: &administration_di::DI,
    user_di: &user::infrastructure::config::DI,
    access: &Arc<AccessContextBuilder>,
) -> Result<
    (
        SchedulingServices,
        Arc<dyn ::scheduling::domain::repository::AppointmentUsage>,
    ),
    ClickCareError,
> {
    let scheduling_err = |e: ::scheduling::domain::error::SchedulingError| {
        ClickCareError::generic(format!("Error al preparar la agenda ({e})"))
    };
    let repositories = ::scheduling::infrastructure::config::repositories(resolved_url)
        .await
        .map_err(scheduling_err)?;
    let reminder_storage = ::scheduling::infrastructure::worker::reminder_storage(resolved_url)
        .await
        .map_err(scheduling_err)?;
    let patient_use_cases = Arc::new(
        administration::application::patient_usecase::PatientUseCases::new(
            administration.state.clone(),
        ),
    );
    let scheduling_state = ::scheduling::application::state::SchedulingState {
        schedules: repositories.schedules,
        appointments: repositories.appointments,
        reminders: repositories.reminders,
        clinics: Arc::new(scheduling_adapters::ClinicDirectoryAdapter {
            organizations: Arc::clone(&administration.state.organization_repository),
            memberships: Arc::clone(&administration.state.membership_repository),
            users: Arc::clone(&user_di.user_repository),
        }),
        patients: Arc::new(scheduling_adapters::PatientRegistryAdapter {
            patients: Arc::clone(&administration.state.patient_repository),
            links: Arc::clone(&administration.patient_links),
            patient_use_cases,
            users: Arc::clone(&user_di.user_repository),
        }),
        identity: Arc::new(scheduling_adapters::IdentityVerificationAdapter {
            users: Arc::clone(&user_di.user_repository),
            access: Arc::clone(access),
        }),
        notifier: scheduling_adapters::notification_sender()?,
        scheduler: Arc::new(
            ::scheduling::infrastructure::worker::ApalisReminderScheduler {
                storage: reminder_storage.clone(),
            },
        ),
        clock: Arc::new(::scheduling::application::integration::SystemClock),
        config: scheduling_config(),
    };
    let schedule_use_cases = Arc::new(
        ::scheduling::application::schedule_usecase::ScheduleUseCases::new(
            scheduling_state.clone(),
        ),
    );
    let scheduling = SchedulingServices {
        public_api: PublicSchedulingApiImpl::new(Arc::clone(&schedule_use_cases), Arc::clone(access)),
        api: SchedulingApiImpl::new(
            schedule_use_cases,
            Arc::new(
                ::scheduling::application::booking_usecase::BookingUseCases::new(
                    scheduling_state.clone(),
                ),
            ),
            Arc::new(
                ::scheduling::application::reception_usecase::ReceptionUseCases::new(
                    scheduling_state.clone(),
                ),
            ),
            Arc::new(
                ::scheduling::application::walk_in_usecase::WalkInUseCases::new(
                    scheduling_state.clone(),
                ),
            ),
            Arc::clone(access),
        ),
        reminders: Arc::new(
            ::scheduling::application::reminder_usecase::ReminderUseCases::new(scheduling_state),
        ),
        reminder_storage,
    };
    Ok((scheduling, repositories.usage))
}

/// Espera a `Ctrl-C` para permitir un apagado ordenado del servidor gRPC.
async fn shutdown_signal() {
    if let Err(e) = tokio::signal::ctrl_c().await {
        tracing::error!("Error al escuchar la señal de apagado: {e}");
        return;
    }
    info!("Señal de apagado recibida, deteniendo el servidor");
}
