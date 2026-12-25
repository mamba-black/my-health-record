use crate::application::dto::create_clinic::*;
use crate::application::root_organization::RootOrganizationUseCase;
use crate::application::state::AdministrationState;
use crate::domain::membership::Membership;
use crate::domain::organization::Organization;
use crate::domain::practitioner::Practitioner;
use app_core::application::UseCase;
use app_core::domain::access::{MembershipRole, MembershipStatus};
use app_core::domain::fhir::{ContactPoint, HumanName, Person, PersonLinkTarget};
use async_trait::async_trait;
use tracing::info;
use uuid::{Uuid, Version};

/// Crea una clínica y deja a quien la solicita como su propietario.
pub type CreateClinicUseCase = dyn UseCase<
        Command = CreateClinicCommand,
        Response = CreateClinicResponse,
        Error = CreateClinicError,
    >;

pub(crate) struct CreateClinicUseCaseImpl {
    pub(crate) state: AdministrationState,
}

#[async_trait]
impl UseCase for CreateClinicUseCaseImpl {
    type Command = CreateClinicCommand;
    type Response = CreateClinicResponse;
    type Error = CreateClinicError;

    /// Flujo: crear la `Organization` bajo la raíz de su dueño, dejarlo como propietario
    /// y materializar su `Practitioner`. Un dueño puede tener varias clínicas.
    async fn execute(&self, command: Self::Command) -> Result<Self::Response, Self::Error> {
        let owner_user_id = self.parse_owner_user_id(&command.owner_user_id)?;

        let clinic_name = command.name.trim().to_string();
        if clinic_name.is_empty() {
            return Err(CreateClinicError::EmptyName);
        }

        let subdomain = self.validate_subdomain(&command.subdomain)?;

        // Repetir la creación con el mismo enlace devuelve esa clínica; un enlace ajeno
        // se rechaza.
        if let Some((organization_id, _)) = self
            .state
            .organization_repository
            .find_organization_and_network_by_subdomain(&subdomain)
            .await?
        {
            let existing = self
                .state
                .organization_repository
                .find_by_id(&organization_id)
                .await?
                .filter(|organization| organization.owner_user_id == owner_user_id)
                .ok_or(CreateClinicError::SubdomainAlreadyExists(subdomain))?;
            return self
                .existing(existing.id, existing.network_id, &owner_user_id, &command)
                .await;
        }

        // La clínica cuelga siempre de la Organization raíz de su dueño (`partOf`): la
        // red no la elige el cliente.
        let root = RootOrganizationUseCase::new(self.state.clinical_network_repository.clone())
            .ensure_for_owner(
                owner_user_id,
                &format!("Organización de {}", command.given_name.trim()),
            )
            .await?;
        let network_id = root.id;

        let organization = Organization::new(
            Uuid::now_v7(),
            network_id,
            subdomain,
            clinic_name,
            command.tax_id.clone(),
            owner_user_id,
        );
        self.state
            .organization_repository
            .save(&organization)
            .await?;
        info!(
            "Clínica creada: id={} subdomain={} para el propietario user_id={owner_user_id}",
            organization.id, organization.subdomain
        );

        // Quien crea la clínica es su dueño desde el primer momento, aunque la clínica
        // siga pendiente de activación.
        self.state
            .membership_repository
            .insert(&Membership::new(
                organization.id,
                owner_user_id,
                MembershipRole::Owner,
                MembershipStatus::Active,
            ))
            .await?;

        let practitioner_id = self
            .ensure_practitioner(&organization.id, &owner_user_id, &command)
            .await?;

        // Person.link del dueño: su raíz y la clínica nueva.
        for target in [root.id, organization.id] {
            self.state
                .person_links
                .link(&owner_user_id, PersonLinkTarget::Organization(target))
                .await?;
        }

        Ok(CreateClinicResponse {
            organization_id: organization.id,
            network_id,
            practitioner_id,
            already_existed: false,
        })
    }
}

impl CreateClinicUseCaseImpl {
    /// Respuesta para una clínica que ya existía.
    async fn existing(
        &self,
        organization_id: Uuid,
        network_id: Uuid,
        owner_user_id: &Uuid,
        command: &CreateClinicCommand,
    ) -> Result<CreateClinicResponse, CreateClinicError> {
        let practitioner_id = self
            .ensure_practitioner(&organization_id, owner_user_id, command)
            .await?;
        Ok(CreateClinicResponse {
            organization_id,
            network_id,
            practitioner_id,
            already_existed: true,
        })
    }

    /// Colegiatura provisional cuando el propietario aún no declara la suya.
    ///
    /// El número real se registra más adelante, al activar su perfil profesional.
    const PENDING_MEDICAL_LICENSE: &str = "CMP-PENDIENTE";

    /// Subdominios reservados por la plataforma que no pueden asignarse a clínicas individuales.
    const RESERVED_SUBDOMAINS: &[&str] = &["app", "api", "admin", "www", "static"];

    /// Materializa la ficha del propietario en esa clínica, salvo que ya exista.
    async fn ensure_practitioner(
        &self,
        organization_id: &Uuid,
        owner_user_id: &Uuid,
        command: &CreateClinicCommand,
    ) -> Result<Uuid, CreateClinicError> {
        if let Some(practitioner_id) = self
            .state
            .practitioner_repository
            .find_id_by_user_id(organization_id, owner_user_id)
            .await?
        {
            return Ok(practitioner_id);
        }

        let practitioner = Practitioner::new(
            Uuid::now_v7(),
            *organization_id,
            *owner_user_id,
            command
                .medical_license_number
                .clone()
                .unwrap_or_else(|| Self::PENDING_MEDICAL_LICENSE.to_string()),
            self.build_owner_person(owner_user_id, command),
        );

        self.state
            .practitioner_repository
            .save(&practitioner)
            .await?;
        info!(
            "Ficha de profesional creada: id={} en la clínica {organization_id}",
            practitioner.id
        );

        Ok(practitioner.id)
    }

    /// Valida el formato del subdominio y rechaza nombres reservados.
    pub fn validate_subdomain(&self, subdomain: &str) -> Result<String, CreateClinicError> {
        let normalized = subdomain.trim().to_lowercase();
        if normalized.is_empty() {
            return Err(CreateClinicError::EmptySubdomain);
        }
        if Self::RESERVED_SUBDOMAINS.contains(&normalized.as_str()) {
            return Err(CreateClinicError::ReservedSubdomain(normalized));
        }

        let is_valid = normalized
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
            && !normalized.starts_with('-')
            && !normalized.ends_with('-');

        if !is_valid {
            return Err(CreateClinicError::InvalidSubdomainFormat(normalized));
        }

        Ok(normalized)
    }

    /// Valida que el identificador del propietario sea un UUID v7.
    fn parse_owner_user_id(&self, raw: &str) -> Result<Uuid, CreateClinicError> {
        match Uuid::parse_str(raw) {
            Ok(uuid) if uuid.get_version() == Some(Version::SortRand) => Ok(uuid),
            _ => Err(CreateClinicError::InvalidOwnerUserId(raw.to_string())),
        }
    }

    /// Mapea los campos planos del comando al recurso FHIR `Person` del dominio.
    ///
    /// Nunca se filtra la estructura plana del DTO dentro de la entidad: entra al
    /// dominio ya convertida en Value Objects.
    fn build_owner_person(&self, owner_user_id: &Uuid, command: &CreateClinicCommand) -> Person {
        let name = HumanName::new(
            vec![command.given_name.clone()],
            command.family_name.clone(),
            command.second_family_name.clone(),
        );

        let mut telecom = Vec::new();
        if let Some(email) = &command.email {
            telecom.push(ContactPoint::primary_email(email.clone()));
        }
        if let Some(phone) = &command.phone {
            telecom.push(ContactPoint::phone(phone.clone(), None));
        }

        Person::new(*owner_user_id, name, telecom, None, None)
    }
}

#[cfg(test)]
mod test {
    use super::*;
    use crate::domain::clinical_network::ClinicalNetwork;
    use crate::domain::clinical_network::clinical_network_repository::ClinicalNetworkRepository;
    use crate::domain::organization::organization_repository::OrganizationRepository;
    use crate::domain::patient::Patient;
    use crate::domain::patient::patient_repository::PatientRepository;
    use crate::domain::practitioner::practitioner_repository::PractitionerRepository;
    use app_core::domain::error::ClickCareError;
    use std::sync::Arc;
    use std::sync::Mutex;

    /// Repositorio en memoria que registra lo guardado y puede simular preexistencia.
    #[derive(Default)]
    struct SpyRepository {
        existing_id: Option<Uuid>,
        saved_networks: Mutex<Vec<ClinicalNetwork>>,
        saved_organizations: Mutex<Vec<Organization>>,
        saved_practitioners: Mutex<Vec<Practitioner>>,
    }

    impl SpyRepository {
        fn empty() -> Arc<Self> {
            Arc::new(Self::default())
        }

        fn holding(existing_id: Uuid) -> Arc<Self> {
            Arc::new(Self {
                existing_id: Some(existing_id),
                ..Default::default()
            })
        }
    }

    #[async_trait]
    impl ClinicalNetworkRepository for SpyRepository {
        async fn find_by_id(&self, _id: &Uuid) -> Result<Option<ClinicalNetwork>, ClickCareError> {
            Ok(None)
        }

        async fn find_by_owner(
            &self,
            owner_user_id: &Uuid,
        ) -> Result<Option<ClinicalNetwork>, ClickCareError> {
            Ok(self
                .saved_networks
                .lock()
                .expect("El mutex del espía no debió envenenarse")
                .iter()
                .find(|n| n.owner_user_id == Some(*owner_user_id))
                .cloned())
        }

        async fn save(&self, network: &ClinicalNetwork) -> Result<(), ClickCareError> {
            self.saved_networks
                .lock()
                .expect("El mutex del espía no debió envenenarse")
                .push(network.clone());
            Ok(())
        }
    }

    #[async_trait]
    impl OrganizationRepository for SpyRepository {
        async fn find_id_by_owner_user_id(
            &self,
            _owner_user_id: &Uuid,
        ) -> Result<Option<Uuid>, ClickCareError> {
            Ok(self.existing_id)
        }

        async fn find_organization_and_network_by_subdomain(
            &self,
            subdomain: &str,
        ) -> Result<Option<(Uuid, Uuid)>, ClickCareError> {
            let organizations = self.saved_organizations.lock().unwrap();
            Ok(organizations
                .iter()
                .find(|organization| organization.subdomain == subdomain)
                .map(|organization| (organization.id, organization.network_id)))
        }

        async fn find_by_id(&self, id: &Uuid) -> Result<Option<Organization>, ClickCareError> {
            let organizations = self.saved_organizations.lock().unwrap();
            Ok(organizations.iter().find(|o| o.id == *id).cloned())
        }

        async fn update_setup(&self, _organization: &Organization) -> Result<(), ClickCareError> {
            Ok(())
        }

        async fn find_by_custom_domain(
            &self,
            _domain: &str,
        ) -> Result<Option<Organization>, ClickCareError> {
            Ok(None)
        }

        async fn save(&self, organization: &Organization) -> Result<(), ClickCareError> {
            self.saved_organizations
                .lock()
                .expect("El mutex del espía no debió envenenarse")
                .push(organization.clone());
            Ok(())
        }
    }

    #[async_trait]
    impl PractitionerRepository for SpyRepository {
        async fn find_id_by_user_id(
            &self,
            _organization_id: &Uuid,
            _user_id: &Uuid,
        ) -> Result<Option<Uuid>, ClickCareError> {
            Ok(self.existing_id)
        }

        async fn save(&self, practitioner: &Practitioner) -> Result<(), ClickCareError> {
            self.saved_practitioners
                .lock()
                .expect("El mutex del espía no debió envenenarse")
                .push(practitioner.clone());
            Ok(())
        }
    }

    #[async_trait]
    impl PatientRepository for SpyRepository {
        async fn search(
            &self,
            _organization_id: &Uuid,
            _name: &str,
        ) -> Result<Vec<Patient>, ClickCareError> {
            Ok(vec![])
        }

        async fn find_by_id(
            &self,
            _organization_id: &Uuid,
            _id: &Uuid,
        ) -> Result<Option<Patient>, ClickCareError> {
            Ok(None)
        }

        async fn find_by_document(
            &self,
            _organization_id: &Uuid,
            _identifier: &app_core::domain::fhir::Identifier,
        ) -> Result<Option<Patient>, ClickCareError> {
            Ok(None)
        }

        async fn exists_by_user_id(
            &self,
            _organization_id: &Uuid,
            _user_id: &Uuid,
        ) -> Result<bool, ClickCareError> {
            Ok(false)
        }

        async fn save(&self, _patient: &Patient) -> Result<(), ClickCareError> {
            Ok(())
        }
    }

    fn use_case_with(
        network: Arc<SpyRepository>,
        organization: Arc<SpyRepository>,
        practitioner: Arc<SpyRepository>,
    ) -> CreateClinicUseCaseImpl {
        CreateClinicUseCaseImpl {
            state: AdministrationState {
                clinical_network_repository: network,
                organization_repository: organization,
                patient_repository: SpyRepository::empty(),
                practitioner_repository: practitioner,
                membership_repository: Arc::new(
                    crate::testing::InMemoryMembershipRepository::default(),
                ),
                person_links: Arc::new(crate::testing::InMemoryPersonLinks::default()),
            },
        }
    }

    fn command_for(owner_user_id: &str) -> CreateClinicCommand {
        CreateClinicCommand {
            owner_user_id: owner_user_id.to_string(),
            name: "Clínica San Borja".to_string(),
            subdomain: "san-borja".to_string(),
            tax_id: Some("20512345678".to_string()),
            given_name: "Ana".to_string(),
            family_name: Some("Ramírez".to_string()),
            second_family_name: Some("Salazar".to_string()),
            email: Some("ana@example.com".to_string()),
            phone: Some("+51999888777".to_string()),
            medical_license_number: None,
        }
    }

    #[tokio::test]
    async fn creates_the_clinic_and_the_owner_practitioner() {
        let spy = SpyRepository::empty();
        let owner_user_id = Uuid::now_v7();

        let response = use_case_with(Arc::clone(&spy), Arc::clone(&spy), Arc::clone(&spy))
            .execute(command_for(&owner_user_id.to_string()))
            .await
            .expect("La creación de la clínica no debió fallar");

        assert!(!response.already_existed);

        let clinics = spy.saved_organizations.lock().unwrap();
        assert_eq!(clinics.len(), 1, "Debió crear una clínica");
        assert_eq!(clinics[0].owner_user_id, owner_user_id);
        assert_eq!(clinics[0].subdomain, "san-borja");
        assert_eq!(clinics[0].tax_id.as_deref(), Some("20512345678"));

        let networks = spy.saved_networks.lock().unwrap();
        assert_eq!(
            networks.len(),
            1,
            "Debió crear la Organization raíz del dueño"
        );
        assert_eq!(networks[0].owner_user_id, Some(owner_user_id));
        assert_eq!(
            clinics[0].network_id, networks[0].id,
            "La clínica cuelga de la raíz"
        );

        let fichas = spy.saved_practitioners.lock().unwrap();
        assert_eq!(fichas.len(), 1, "Debió crear la ficha del propietario");
        assert_eq!(
            fichas[0].organization_id, response.organization_id,
            "La ficha debe colgar de la clínica recién creada"
        );
        assert_eq!(
            fichas[0].medical_license_number,
            CreateClinicUseCaseImpl::PENDING_MEDICAL_LICENSE,
            "Sin colegiatura declarada debe quedar la provisional"
        );
    }

    /// Reintentar con el mismo enlace no produce otra clínica; con un enlace nuevo, sí.
    #[tokio::test]
    async fn repeats_by_subdomain_and_allows_a_second_clinic() {
        let spy = SpyRepository::empty();
        let use_case = use_case_with(Arc::clone(&spy), Arc::clone(&spy), Arc::clone(&spy));
        let command = command_for(&Uuid::now_v7().to_string());

        let first = use_case.execute(command.clone()).await.expect("primera");
        let again = use_case.execute(command.clone()).await.expect("reintento");
        assert!(again.already_existed);
        assert_eq!(again.organization_id, first.organization_id);

        let mut other = command;
        other.subdomain = "segunda-sede".to_string();
        let second = use_case.execute(other).await.expect("segunda clínica");
        assert!(!second.already_existed);
        assert_eq!(spy.saved_organizations.lock().unwrap().len(), 2);
    }

    #[rstest::rstest]
    #[case::empty("")]
    #[case::not_a_uuid("no-soy-un-uuid")]
    #[case::uuid_v4("f47ac10b-58cc-4372-a567-0e02b2c3d479")]
    #[tokio::test]
    async fn rejects_an_owner_user_id_that_is_not_uuid_v7(#[case] owner_user_id: &str) {
        let spy = SpyRepository::empty();
        let result = use_case_with(Arc::clone(&spy), Arc::clone(&spy), Arc::clone(&spy))
            .execute(command_for(owner_user_id))
            .await;

        assert!(
            matches!(result, Err(CreateClinicError::InvalidOwnerUserId(_))),
            "Debió rechazar el identificador {owner_user_id}"
        );
    }

    #[tokio::test]
    async fn rejects_a_clinic_name_that_is_only_whitespace() {
        let spy = SpyRepository::empty();
        let mut command = command_for(&Uuid::now_v7().to_string());
        command.name = "   ".to_string();

        let result = use_case_with(Arc::clone(&spy), Arc::clone(&spy), Arc::clone(&spy))
            .execute(command)
            .await;

        assert!(matches!(result, Err(CreateClinicError::EmptyName)));
    }

    #[rstest::rstest]
    #[case::empty("")]
    #[case::reserved_app("app")]
    #[case::reserved_api("api")]
    #[case::reserved_admin("admin")]
    #[case::reserved_www("www")]
    #[case::reserved_static("static")]
    #[case::invalid_chars("san_borja!")]
    #[case::starts_with_dash("-san-borja")]
    #[case::ends_with_dash("san-borja-")]
    #[tokio::test]
    async fn rejects_invalid_or_reserved_subdomain(#[case] subdomain: &str) {
        let spy = SpyRepository::empty();
        let mut command = command_for(&Uuid::now_v7().to_string());
        command.subdomain = subdomain.to_string();

        let result = use_case_with(Arc::clone(&spy), Arc::clone(&spy), Arc::clone(&spy))
            .execute(command)
            .await;

        assert!(
            matches!(
                result,
                Err(CreateClinicError::EmptySubdomain)
                    | Err(CreateClinicError::ReservedSubdomain(_))
                    | Err(CreateClinicError::InvalidSubdomainFormat(_))
            ),
            "Debió rechazar el subdominio {subdomain}"
        );
    }

    #[tokio::test]
    async fn rejects_duplicate_subdomain() {
        let spy = SpyRepository::empty();
        let owner1 = Uuid::now_v7();
        let owner2 = Uuid::now_v7();

        let res1 = use_case_with(Arc::clone(&spy), Arc::clone(&spy), Arc::clone(&spy))
            .execute(command_for(&owner1.to_string()))
            .await;
        assert!(res1.is_ok());

        let res2 = use_case_with(Arc::clone(&spy), Arc::clone(&spy), Arc::clone(&spy))
            .execute(command_for(&owner2.to_string()))
            .await;
        assert!(
            matches!(res2, Err(CreateClinicError::SubdomainAlreadyExists(_))),
            "Debió rechazar subdominio duplicado"
        );
    }
}
