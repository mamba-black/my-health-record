//! Clínicas independientes: otra red del mismo dueño, con su propia cuenta.
//!
//! Se enlazan solo por `Person.link`, nunca por coincidir el correo.

use administration::application::create_clinic_usecase::CreateClinicUseCase;
use administration::application::dto::create_clinic::{CreateClinicCommand, CreateClinicError};
use administration::application::membership_usecase::MembershipUseCases;
use administration::application::root_organization::RootOrganizationUseCase;
use administration::domain::organization::Organization;
use administration::domain::organization::organization_repository::OrganizationRepository;

use app_core::domain::access::{MembershipRole, MembershipStatus};
use app_core::domain::fhir::PersonLinkTarget;
use app_core::domain::person_link::PersonLinkRegistry;
use std::sync::Arc;
use tonic::Status;
use user::domain::user::User;
use user::domain::user::user_repository::UserRepository;
use uuid::Uuid;

pub struct IndependentClinics {
    pub users: Arc<dyn UserRepository>,
    pub organizations: Arc<dyn OrganizationRepository>,
    pub root_organizations: Arc<RootOrganizationUseCase>,
    pub create_clinic: Arc<CreateClinicUseCase>,
    pub person_links: Arc<dyn PersonLinkRegistry>,
    pub memberships: Arc<MembershipUseCases>,
}

fn internal(error: impl std::fmt::Display) -> Status {
    tracing::error!("Error en las clínicas independientes: {error}");
    Status::internal("No se pudo completar la operación")
}

impl IndependentClinics {
    /// Crea la cuenta, la red y la clínica, y enlaza ambas cuentas.
    pub async fn create(&self, owner: &User, name: &str, subdomain: &str) -> Result<(), Status> {
        let subdomain = subdomain.trim().to_lowercase();
        if self
            .organizations
            .find_organization_and_network_by_subdomain(&subdomain)
            .await
            .map_err(internal)?
            .is_some()
        {
            return Err(Status::already_exists("Otra clínica ya usa ese enlace"));
        }

        let id = Uuid::now_v7();
        let given_name = owner.person.name().given().join(" ");
        let family_name = owner.person.name().family().clone();
        let root = self
            .root_organizations
            .ensure_for_owner(id, &format!("Organización de {given_name}"))
            .await
            .map_err(internal)?;
        let mut account = User::new(
            id.to_string(),
            root.id,
            owner.person.name().given().to_vec(),
            family_name.clone(),
            None,
            None,
            true,
            owner.email(),
            None,
            None,
        )
        .map_err(internal)?;
        // Los datos de la persona se copian para no pedirlos otra vez.
        account.person.name = owner.person.name().clone();
        account.person.telecom = owner.person.telecom.clone();
        account.person.identifier = owner.person.identifier.clone();
        account.person.birth_date = owner.person.birth_date.clone();
        account.address = owner.address.clone();
        account.sex = owner.sex;
        account.preferred_role = owner.preferred_role;
        account.professional = owner.professional.clone();
        self.users.save_user(&account).await.map_err(internal)?;

        let response = self
            .create_clinic
            .execute(CreateClinicCommand {
                owner_user_id: id.to_string(),
                name: name.to_string(),
                subdomain,
                tax_id: None,
                given_name,
                family_name,
                second_family_name: None,
                email: Some(owner.email()),
                phone: None,
                medical_license_number: None,
            })
            .await
            .map_err(|error| match error {
                CreateClinicError::SubdomainAlreadyExists(_) => {
                    Status::already_exists("Otra clínica ya usa ese enlace")
                }
                other => Status::invalid_argument(other.to_string()),
            })?;

        // La cuenta nueva conoce las clínicas de la actual, y la actual, la nueva.
        for clinic in self.owned(&owner.id).await? {
            self.person_links
                .link(&id, PersonLinkTarget::Organization(clinic.id))
                .await
                .map_err(internal)?;
        }
        self.person_links
            .link(
                &owner.id,
                PersonLinkTarget::Organization(response.organization_id),
            )
            .await
            .map_err(internal)
    }

    /// Otra clínica «en mi red» solo sirve si la raíz del dueño es la red de su cuenta:
    /// desde otra red no podría administrarla. La primera clínica no se comprueba.
    pub async fn ensure_same_network(&self, owner: &User) -> Result<(), Status> {
        if self.owned(&owner.id).await?.is_empty() {
            return Ok(());
        }
        let root = self
            .root_organizations
            .ensure_for_owner(owner.id, "Organización")
            .await
            .map_err(internal)?;
        if root.id == owner.network_id {
            Ok(())
        } else {
            Err(Status::failed_precondition(
                "Tu cuenta no es la titular de esta red: abre la clínica como independiente",
            ))
        }
    }

    /// Clínicas de las que la cuenta es dueña activa.
    async fn owned(&self, account: &Uuid) -> Result<Vec<Organization>, Status> {
        Ok(self
            .memberships
            .list_for_user(account)
            .await
            .map_err(internal)?
            .into_iter()
            .filter(|entry| {
                entry.membership.role == MembershipRole::Owner
                    && entry.membership.status == MembershipStatus::Active
            })
            .map(|entry| entry.organization)
            .collect())
    }

    /// Clínicas de las otras cuentas del mismo dueño. Una cuenta cuenta como suya solo
    /// mientras el enlace va en los dos sentidos.
    pub async fn list(&self, owner: &User) -> Result<Vec<Organization>, Status> {
        let mine: Vec<Uuid> = self.owned(&owner.id).await?.iter().map(|c| c.id).collect();
        let mut siblings = Vec::new();
        let mut independent: Vec<Organization> = Vec::new();
        for target in self
            .person_links
            .links_of(&owner.id)
            .await
            .map_err(internal)?
        {
            let PersonLinkTarget::Organization(id) = target else {
                continue;
            };
            let Some(clinic) = self.organizations.find_by_id(&id).await.map_err(internal)? else {
                continue;
            };
            let sibling = clinic.owner_user_id;
            if sibling == owner.id
                || clinic.network_id == owner.network_id
                || siblings.contains(&sibling)
            {
                continue;
            }
            siblings.push(sibling);
            let back = self
                .person_links
                .links_of(&sibling)
                .await
                .map_err(internal)?;
            if back.iter().any(
                |target| matches!(target, PersonLinkTarget::Organization(id) if mine.contains(id)),
            ) {
                independent.extend(self.owned(&sibling).await?);
            }
        }
        Ok(independent)
    }
}
