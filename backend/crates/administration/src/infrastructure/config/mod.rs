use crate::application::create_clinic_usecase::{CreateClinicUseCase, CreateClinicUseCaseImpl};
use crate::application::invitation_usecase::InvitationUseCases;
use crate::application::membership_usecase::MembershipUseCases;
use crate::infrastructure::repository::invitation_repository_impl::InvitationRepositoryImpl;
use crate::application::root_organization::RootOrganizationUseCase;
use crate::application::state::AdministrationState;
use crate::domain::clinical_network::clinical_network_repository::ClinicalNetworkRepository;
use crate::domain::membership::membership_repository::MembershipRepository;
use crate::domain::organization::clinic_operation_repository::ClinicOperationRepository;
use crate::domain::organization::organization_repository::OrganizationRepository;
use crate::domain::patient::patient_link_repository::PatientLinkRepository;
use crate::domain::patient::patient_repository::PatientRepository;
use crate::domain::practitioner::practitioner_repository::PractitionerRepository;
use crate::infrastructure::entrypoint::subscriber::user_created_handler::handle_user_created_event;
use crate::infrastructure::repository::clinic_operation_repository_impl::ClinicOperationRepositoryImpl;
use crate::infrastructure::repository::clinical_network_repository_impl::{
    ClinicalNetworkRecord, ClinicalNetworkRepositoryImpl,
};
use crate::infrastructure::repository::membership_repository_impl::{
    MembershipRecord, MembershipRepositoryImpl,
};
use crate::infrastructure::repository::organization_repository_impl::{
    OrganizationRecord, OrganizationRepositoryImpl,
};
use crate::infrastructure::repository::patient_link_repository_impl::{
    PatientLinkRecord, PatientLinkRepositoryImpl,
};
use crate::infrastructure::repository::patient_repository_impl::{
    PatientRecord, PatientRepositoryImpl,
};
use crate::infrastructure::repository::practitioner_repository_impl::{
    PractitionerRecord, PractitionerRepositoryImpl,
};
use apalis::layers::WorkerBuilderExt;
use apalis::layers::retry::RetryPolicy;
use apalis::prelude::{Data, WorkerBuilder};
use apalis_postgres::{Config, PgPool, PostgresStorage};
use app_core::domain::error::ClickCareError;
use app_core::domain::event::UserCreatedEvent;
use app_core::domain::person_link::PersonLinkRegistry;
use app_core::infrastructure::transport::UserCreatedEventDto;
use std::env::var;
use std::sync::Arc;
use toasty::{Db, models};
use tracing::{info, trace};

/// Número de reintentos ante un fallo del handler antes de marcar la tarea como fallida.
const MAX_RETRIES: usize = 3;

/// Identificador del worker, visible en la tabla `apalis.workers`.
const WORKER_NAME: &str = "administration-worker";

/// Origen de datos y configuración de conexión del contexto acotado de administración.
pub enum DBType {
    /// Conexión a base de datos PostgreSQL.
    /// Si es `Some(database_url)`, utiliza dicha cadena de conexión.
    /// Si es `None`, lee la variable de entorno `DATABASE_URL` (o `PG_URL` como respaldo).
    Postgres(Option<String>),
}

// ─── DI container ────────────────────────────────────────────────────────────

/// Contenedor de Inyección de Dependencias para el Bounded Context de Administración.
///
/// Encapsula las instancias concretas de infraestructura (almacenamiento de cola Apalis,
/// repositorios Toasty DB) y expone los casos de uso y puertos necesarios.
pub struct DI {
    /// Almacenamiento PostgreSQL exclusivo para procesar tareas de la cola Apalis.
    storage: PostgresStorage<UserCreatedEventDto>,
    /// Estado con repositorios de dominio inyectados en los workers.
    pub state: AdministrationState,
    /// Caso de uso para crear y registrar una nueva clínica u hospital.
    pub create_clinic_use_case: Arc<CreateClinicUseCase>,
    /// Casos de uso de membresías y de configuración y activación de la clínica.
    pub membership_use_cases: Arc<MembershipUseCases>,
    /// Invitaciones por código.
    pub invitation_use_cases: Arc<InvitationUseCases>,
    /// Organization raíz de cada dueño.
    pub root_organization_use_case: Arc<RootOrganizationUseCase>,
    /// Vínculos de pacientes registrados sin cuenta (los usa la agenda).
    pub patient_links: Arc<dyn PatientLinkRepository>,
    /// Clínicas de todas las redes, solo para quien opera la plataforma.
    pub clinic_operations: Arc<dyn ClinicOperationRepository>,
}

// ─── Constructores ───────────────────────────────────────────────────────────

/// Construye el DI del contexto acotado con implementaciones reales de base de datos.
///
/// Abre **dos conexiones independientes** a la base de datos: una exclusiva
/// de la cola de eventos y otra para los repositorios de entidades Toasty. Encolar o
/// consumir un evento nunca comparte pool ni transacción con la persistencia del
/// agregado.
/// `person_links` es el registro de `Person.link` del contexto `user`: lo conecta
/// `bin/clickcare`, porque este crate no depende de `user`.
pub async fn new(
    database_type: DBType,
    person_links: Arc<dyn PersonLinkRegistry>,
) -> Result<DI, ClickCareError> {
    let database_url = resolve_db_url(database_type);
    trace!("URL de la base de datos: {database_url}");

    let storage = build_event_storage(&database_url).await?;
    let (state, db) = build_state(&database_url, person_links).await?;
    let invitation_use_cases = Arc::new(InvitationUseCases {
        state: state.clone(),
        invitations: Arc::new(InvitationRepositoryImpl { db: db.clone() }),
    });
    let patient_links: Arc<dyn PatientLinkRepository> =
        Arc::new(PatientLinkRepositoryImpl { db: db.clone() });
    let clinic_operations: Arc<dyn ClinicOperationRepository> =
        Arc::new(ClinicOperationRepositoryImpl { db });

    let create_clinic_use_case = Arc::new(CreateClinicUseCaseImpl {
        state: state.clone(),
    });

    let membership_use_cases = Arc::new(MembershipUseCases::new(state.clone()));
    let root_organization_use_case = Arc::new(RootOrganizationUseCase::new(Arc::clone(
        &state.clinical_network_repository,
    )));

    Ok(DI {
        storage,
        state,
        create_clinic_use_case,
        membership_use_cases,
        invitation_use_cases,
        root_organization_use_case,
        patient_links,
        clinic_operations,
    })
}

impl DI {
    /// Devuelve un clon del almacenamiento de la cola Apalis para su monitoreo en `apalis-board`.
    pub fn storage(&self) -> PostgresStorage<UserCreatedEventDto> {
        self.storage.clone()
    }

    /// Corre el worker que consume [`UserCreatedEvent`] hasta que el proceso termine.
    ///
    /// El worker se construye aquí dentro a propósito: así el tipo genérico que
    /// produce [`WorkerBuilder`] nunca cruza la frontera del crate y quien llama
    /// solo necesita conocer `DI`.
    ///
    /// El handler se envuelve en un cierre para que Apalis extraiga el estado y se
    /// lo entregue por referencia. De ese modo `handle_user_created_event` sigue
    /// siendo una función de aplicación pura, sin conocer [`Data`] ni Apalis.
    pub async fn run_worker(self) -> Result<(), ClickCareError> {
        info!(
            "Iniciando '{WORKER_NAME}' sobre la cola '{}'",
            UserCreatedEvent::QUEUE
        );

        WorkerBuilder::new(WORKER_NAME)
            .backend(self.storage)
            .data(self.state)
            .retry(RetryPolicy::retries(MAX_RETRIES))
            .build(
                |message: UserCreatedEventDto, state: Data<AdministrationState>| async move {
                    handle_user_created_event(message.into(), &state).await
                },
            )
            .run()
            .await
            .map_err(|error| {
                ClickCareError::generic(format!("Error al ejecutar '{WORKER_NAME}' ({error})"))
            })
    }
}

// ─── Helpers privados ────────────────────────────────────────────────────────

/// Resuelve la URL de Postgres a partir de la configuración `DBType`.
fn resolve_db_url(database_type: DBType) -> String {
    match database_type {
        DBType::Postgres(Some(database_url)) => database_url,
        DBType::Postgres(None) => var("DATABASE_URL")
            .or_else(|_| var("PG_URL"))
            .unwrap_or_else(|_| "postgres://user:password@localhost:5432".to_string()),
    }
}

/// Abre el pool exclusivo de la cola y prepara el schema `apalis`.
async fn build_event_storage(
    database_url: &str,
) -> Result<PostgresStorage<UserCreatedEventDto>, ClickCareError> {
    let pool = PgPool::connect(database_url).await.map_err(|error| {
        ClickCareError::generic(format!(
            "Error en la conexion a la DB de la cola de eventos ({error})"
        ))
    })?;

    // Crea el schema `apalis` si aún no existe (migraciones embebidas del crate).
    PostgresStorage::setup(&pool).await.map_err(|error| {
        ClickCareError::generic(format!("Error al preparar el schema de Apalis ({error})"))
    })?;

    let config = Config::new(UserCreatedEvent::QUEUE);
    Ok(PostgresStorage::new_with_config(&pool, &config))
}

/// Abre la conexión de los repositorios de entidades y arma el estado del worker.
async fn build_state(
    database_url: &str,
    person_links: Arc<dyn PersonLinkRegistry>,
) -> Result<(AdministrationState, Db), ClickCareError> {
    let db: Db = toasty::Db::builder()
        .models(models!(
            ClinicalNetworkRecord,
            OrganizationRecord,
            PatientRecord,
            PractitionerRecord,
            MembershipRecord,
            PatientLinkRecord
        ))
        .connect(database_url)
        .await
        .map_err(|error| {
            ClickCareError::generic(format!(
                "Error en la conexion a la Toasty DB [{database_url}] ({error})"
            ))
        })?;

    let clinical_network_repository: Arc<dyn ClinicalNetworkRepository> =
        Arc::new(ClinicalNetworkRepositoryImpl { db: db.clone() });
    let organization_repository: Arc<dyn OrganizationRepository> =
        Arc::new(OrganizationRepositoryImpl { db: db.clone() });
    let patient_repository: Arc<dyn PatientRepository> =
        Arc::new(PatientRepositoryImpl { db: db.clone() });
    let practitioner_repository: Arc<dyn PractitionerRepository> =
        Arc::new(PractitionerRepositoryImpl { db: db.clone() });
    let membership_repository: Arc<dyn MembershipRepository> =
        Arc::new(MembershipRepositoryImpl { db: db.clone() });

    Ok((
        AdministrationState {
            clinical_network_repository,
            organization_repository,
            patient_repository,
            practitioner_repository,
            membership_repository,
            person_links,
        },
        db,
    ))
}
