# Guías del Repositorio y Visión General del Proyecto

> **Marco de referencia de las rutas**: todas las rutas de este documento se escriben
> **desde la raíz del repositorio**, no desde la carpeta que lo contiene. Por eso llevan
> el prefijo `backend/`. El `CLAUDE.md` de la raíz solo contiene `@backend/AGENTS.md`,
> así que este archivo se carga completo al arrancar una sesión, tanto desde la raíz como
> desde `backend/`, y las rutas resuelven igual en ambos casos.
>
> Dos excepciones, deliberadas:
>
> * El **destino** de los enlaces Markdown queda relativo a este archivo
>   (`[backend/crates/user/AGENTS.md](crates/user/AGENTS.md)`). GitHub resuelve los
>   enlaces relativos desde la carpeta del archivo; prefijarlos los rompería. El texto
>   visible sí lleva el prefijo.
> * Las rutas **internas a un crate** (`src/domain/`, `src/infrastructure/config/mod.rs`,
>   `tests/steps/`) se miden desde la raíz de ese crate, y por eso no llevan prefijo.
>
> Los comandos de `cargo` se ejecutan dentro de `backend/`, que es la raíz del Cargo
> Workspace.

## Descripción del Proyecto

**My Health Record (Backend)** es un servicio de backend en Rust 2024 para la gestión de salud que sigue la **Arquitectura Cebolla (Onion Architecture)** y un **Cargo Workspace por Contextos Acotados (*Bounded Context Crates*)** estrictamente alineado con el estándar **HL7 FHIR R4**. Proporciona una API gRPC de alto rendimiento (utilizando `tonic` y `axum`) con soporte gRPC-Web.

---

## 1. Principios Arquitectónicos

### 1.1. Diseño Guiado por el Dominio (DDD) y Alineación con HL7 FHIR
* **Protección y Límites del Dominio**: Adherencia estricta a DDD para proteger el dominio y mantener los contextos acotados aislados. Las entidades del dominio se modelan siguiendo **HL7 FHIR R4**.
* **Arquitectura de Crates por Bounded Contexts (C4 Nivel 2)**:
  Estructurado en un **Cargo Workspace por Contextos Acotados** (miembros declarados uno a uno en `backend/Cargo.toml`), donde cada Bounded Context es una Crate de Rust (`backend/crates/<dominio>`) que agrupa sus Entidades y Agregados (`src/domain/`).

```mermaid
flowchart TB
    classDef container fill:#2d3748,stroke:#4a5568,stroke-width:2px,color:#fff;
    classDef domainMod fill:#1a202c,stroke:#718096,stroke-width:1px,color:#cbd5e0;
    classDef db fill:#0d1117,stroke:#4a5568,stroke-width:1.5px,color:#cbd5e0;

    subgraph Boundaries["ClickCare - Ecosistema Ampliado FHIR (Cargo Workspace)"]

        subgraph Domain_User["crates/user (Identity & Security)"]
            direction TB
            UserC["<b>Auth & Account</b><br/><i>Gestión de credenciales e identidades.</i><br/>──────<br/><b>[Foundation / Security]</b><br/>• User / Auth Account<br/>• Person"]:::container
            UM_Auth["src/domain/auth_account.rs"]:::domainMod
            UM_Person["src/domain/person.rs"]:::domainMod
            UserDB[("User DB")]:::db
            UserC --- UM_Auth
            UserC --- UM_Person
            UserC --- UserDB
        end

        subgraph Domain_Administration["crates/administration (Gestión Administrativa)"]
            direction TB
            AdminC["<b>Gestión Administrativa</b><br/><i>Actores de salud, locaciones e infraestructura.</i><br/>──────<br/><b>[FHIR Individuals & Entities]</b><br/>• Patient<br/>• Practitioner<br/>• Location<br/>• HealthcareService"]:::container
            AM_Patient["src/domain/patient.rs"]:::domainMod
            AM_Practitioner["src/domain/practitioner.rs"]:::domainMod
            AM_Location["src/domain/location.rs"]:::domainMod
            AM_Service["src/domain/healthcare_service.rs"]:::domainMod
            AdminDB[("Administration DB")]:::db
            AdminC --- AM_Patient
            AdminC --- AM_Practitioner
            AdminC --- AM_Location
            AdminC --- AM_Service
            AdminC --- AdminDB
        end

        subgraph Domain_Scheduling["crates/scheduling (Reserva de Citas)"]
            direction TB
            SchedC["<b>Reserva de Citas</b><br/><i>Agendas, disponibilidad y flujo de citas.</i><br/>──────<br/><b>[FHIR Workflow]</b><br/>• Schedule<br/>• Slot<br/>• Appointment"]:::container
            SM_Schedule["src/domain/schedule.rs"]:::domainMod
            SM_Slot["src/domain/slot.rs"]:::domainMod
            SM_Appointment["src/domain/appointment.rs"]:::domainMod
            SchedDB[("Scheduling DB")]:::db
            SchedC --- SM_Schedule
            SchedC --- SM_Slot
            SchedC --- SM_Appointment
            SchedC --- SchedDB
        end

        subgraph Domain_Clinical["crates/clinical (Historia Clínica)"]
            direction TB
            ClinicalC["<b>Historia Clínica</b><br/><i>Encuentros, diagnósticos, alergias y recetas.</i><br/>──────<br/><b>[FHIR Management / Summary / Care / Forms]</b><br/>• Encounter<br/>• Condition<br/>• AllergyIntolerance<br/>• CarePlan<br/>• MedicationRequest<br/>• Questionnaire"]:::container
            CM_Encounter["src/domain/encounter.rs"]:::domainMod
            CM_Condition["src/domain/condition.rs"]:::domainMod
            CM_Allergy["src/domain/allergy_intolerance.rs"]:::domainMod
            CM_CarePlan["src/domain/care_plan.rs"]:::domainMod
            CM_MedReq["src/domain/medication_request.rs"]:::domainMod
            CM_Quest["src/domain/questionnaire.rs"]:::domainMod
            ClinicalDB[("Clinical DB")]:::db
            ClinicalC --- CM_Encounter
            ClinicalC --- CM_Condition
            ClinicalC --- CM_Allergy
            ClinicalC --- CM_CarePlan
            ClinicalC --- CM_MedReq
            ClinicalC --- CM_Quest
            ClinicalC --- ClinicalDB
        end

        subgraph Domain_Diagnostics["crates/diagnostics (Laboratorio e Imágenes)"]
            direction TB
            DiagC["<b>Laboratorio e Imágenes</b><br/><i>Órdenes clínicas, hallazgos y estudios radiológicos.</i><br/>──────<br/><b>[FHIR Diagnostics]</b><br/>• ServiceRequest<br/>• Observation<br/>• DiagnosticReport<br/>• ImagingStudy<br/>• Specimen"]:::container
            DM_ServiceReq["src/domain/service_request.rs"]:::domainMod
            DM_Observation["src/domain/observation.rs"]:::domainMod
            DM_Report["src/domain/diagnostic_report.rs"]:::domainMod
            DM_Imaging["src/domain/imaging_study.rs"]:::domainMod
            DM_Specimen["src/domain/specimen.rs"]:::domainMod
            DiagDB[("Diagnostics DB")]:::db
            DiagC --- DM_ServiceReq
            DiagC --- DM_Observation
            DiagC --- DM_Report
            DiagC --- DM_Imaging
            DiagC --- DM_Specimen
            DiagC --- DiagDB
        end

        subgraph Domain_Pharmacy["crates/pharmacy (Farmacia e Insumos)"]
            direction TB
            PharmC["<b>Farmacia e Insumos</b><br/><i>Vademécum, dispensa, aplicación y stock.</i><br/>──────<br/><b>[FHIR Medications & Supply]</b><br/>• Medication<br/>• MedicationDispense<br/>• MedicationAdministration<br/>• SupplyRequest / SupplyDelivery"]:::container
            PM_Medication["src/domain/medication.rs"]:::domainMod
            PM_Dispense["src/domain/medication_dispense.rs"]:::domainMod
            PM_Admin["src/domain/medication_administration.rs"]:::domainMod
            PM_Supply["src/domain/supply.rs"]:::domainMod
            PharmDB[("Pharmacy DB")]:::db
            PharmC --- PM_Medication
            PharmC --- PM_Dispense
            PharmC --- PM_Admin
            PharmC --- PM_Supply
            PharmC --- PharmDB
        end

        subgraph Domain_Coverage["crates/coverage (Aseguradoras y Coberturas)"]
            direction TB
            CovC["<b>Aseguradoras y Coberturas</b><br/><i>Pólizas, elegibilidad y reclamos.</i><br/>──────<br/><b>[FHIR Financial / Claims]</b><br/>• Coverage<br/>• Claim / ClaimResponse<br/>• CoverageEligibilityRequest"]:::container
            CovM_Policy["src/domain/policy.rs"]:::domainMod
            CovM_Claim["src/domain/claim.rs"]:::domainMod
            CovM_Eligibility["src/domain/eligibility.rs"]:::domainMod
            CovDB[("Coverage DB")]:::db
            CovC --- CovM_Policy
            CovC --- CovM_Claim
            CovC --- CovM_Eligibility
            CovC --- CovDB
        end

        subgraph Domain_Billing["crates/billing (Facturación)"]
            direction TB
            BillingC["<b>Facturación</b><br/><i>Cargos, comprobantes y balances de cuenta.</i><br/>──────<br/><b>[FHIR Financial]</b><br/>• Account<br/>• Invoice<br/>• ChargeItem"]:::container
            BM_Account["src/domain/account.rs"]:::domainMod
            BM_Invoice["src/domain/invoice.rs"]:::domainMod
            BM_ChargeItem["src/domain/charge_item.rs"]:::domainMod
            BillingDB[("Billing DB")]:::db
            BillingC --- BM_Account
            BillingC --- BM_Invoice
            BillingC --- BM_ChargeItem
            BillingC --- BillingDB
        end

        subgraph Domain_Legal["crates/legal_archive (Archivo Legal y Auditoría)"]
            direction TB
            LegalC["<b>Archivo Legal y Auditoría</b><br/><i>Documentación clínica consolidada y auditoría.</i><br/>──────<br/><b>[FHIR Documents & Security]</b><br/>• Composition<br/>• DocumentReference<br/>• AuditEvent<br/>• Provenance"]:::container
            LM_Composition["src/domain/composition.rs"]:::domainMod
            LM_DocRef["src/domain/document_reference.rs"]:::domainMod
            LM_AuditEvent["src/domain/audit_event.rs"]:::domainMod
            LM_Provenance["src/domain/provenance.rs"]:::domainMod
            LegalDB[("Legal Archive DB")]:::db
            LegalC --- LM_Composition
            LegalC --- LM_DocRef
            LegalC --- LM_AuditEvent
            LegalC --- LM_Provenance
            LegalC --- LegalDB
        end

        subgraph Domain_Communication["crates/communication (Notificaciones y Alertas)"]
            direction TB
            CommC["<b>Notificaciones y Alertas</b><br/><i>Mensajería, avisos y alertas clínicas.</i><br/>──────<br/><b>[FHIR Workflow / Support]</b><br/>• Communication<br/>• Flag"]:::container
            ComM_Message["src/domain/message.rs"]:::domainMod
            ComM_Flag["src/domain/flag.rs"]:::domainMod
            CommDB[("Communication DB")]:::db
            CommC --- ComM_Message
            CommC --- ComM_Flag
            CommC --- CommDB
        end

        %% Relaciones débiles (Apuntadores de Identificador UUIDv7)
        AdminC -.->|user_id| UserC
        SchedC -.->|patient_id / practitioner_id / location_id| AdminC
        ClinicalC -.->|encounter_id / appointment_id| SchedC
        ClinicalC -.->|patient_id / practitioner_id| AdminC
        DiagC -.->|patient_id| AdminC
        DiagC -.->|encounter_id| ClinicalC
        PharmC -.->|patient_id / practitioner_id| AdminC
        PharmC -.->|encounter_id / medication_request_id| ClinicalC
        CovC -.->|patient_id| AdminC
        BillingC -.->|patient_id| AdminC
        BillingC -.->|encounter_id| ClinicalC
        BillingC -.->|coverage_id / claim_id| CovC
        LegalC -.->|patient_id / practitioner_id| AdminC
        LegalC -.->|encounter_id| ClinicalC
        CommC -.->|patient_id| AdminC
    end
```

### 1.2. Decisiones de Diseño y Convenciones
* **Estrategia de Identificadores (UUIDv7)**: Claves primarias e IDs de usuario utilizan UUIDv7 (`Uuid::now_v7()`) para ordenamiento temporal optimizado en índices B-Tree de PostgreSQL.
* **Multi-clínica por discriminador de fila**: los esquemas de PostgreSQL (`identity`, `administration`, …) representan **fronteras de dominio FHIR, no inquilinos**. El aislamiento entre clínicas se resuelve con una columna `organization_id` en cada tabla local de clínica, unicidad **compuesta** `(organization_id, user_id)` e índices B-Tree compuestos `(organization_id, id)`. La misma persona puede ser paciente de varias clínicas, y el mismo médico ejercer en más de una.
  * *Sin particionamiento por clínica*: **no** se usa `PARTITION BY LIST (organization_id)`. Crear una organización tomaría un `AccessExclusiveLock` sobre la tabla padre, bloqueando a todas las clínicas existentes.
  * *Toda entidad local pertenece a una clínica*: no existen expedientes ni fichas sin `organization_id`. Un usuario que aún no pertenece a ninguna clínica no tiene entidades en este contexto.
* **Particionamiento por Hash en PostgreSQL**: Aplicado sobre la clave primaria (UUIDv7) para tablas maestras de crecimiento continuo (`Patient`, `Encounter`).
  * *Lógica de Enrutamiento*: PostgreSQL aplica una función hash criptográfica con efecto avalancha y resuelve `hash(UUIDv7) mod N_particiones = residuo`. Esto garantiza una distribución probabilística y estadísticamente uniforme entre particiones, sin sesgar la carga hacia un solo nodo pese a que los UUIDv7 son temporalmente contiguos.
  * *Transparencia en Consultas*: El motor enruta automáticamente las consultas `WHERE id = $1` calculando el hash internamente. **Nunca** hay que pasar el hash ni la partición en la cláusula SQL.
* **Criterios de Depreciación vs. Conservación Histórica**: La estrategia de particionamiento se elige según el ciclo de vida del dato, no por tamaño.
  * *Conservación Permanente (Hash sobre la clave)*: Tablas maestras e historiales normativos obligatorios (`Patient`, `Encounter`, `Composition` y el resto del archivo legal).
  * *Depreciación / Archivo por Fecha (Range Partitioning)*: Entidades transaccionales que caducan o pierden valor operativo pasado su ciclo de retención legal o financiero (`Invoice`, `AuditEvent`, `Communication`).
* **Encapsulamiento del Dominio y Convención C-GETTER**: Getters de solo lectura autogenerados vía `derive_getters::Getters` (o `bon::Builder` para construcción fluente).
* **Tipos de Datos FHIR Compartidos (`backend/crates/core`)**: `HumanName`, `ContactPoint`, `Identifier`, `Address`, `Attachment` se definen en `app_core::domain::fhir`.
* **Arquitectura Orientada a Eventos con Apalis (`apalis-postgres`)**: `backend/crates/user` emite `UserCreatedEvent` para sincronización asíncrona at-least-once entre Bounded Contexts.

---

### 1.3. Capas de la Arquitectura Cebolla

| Capa | Ruta | Responsabilidad | Dependencias permitidas |
|---|---|---|---|
| **Core** | `backend/crates/core/` | Error transversal (`ClickCareError`), eventos de dominio y Value Objects FHIR compartidos (el trait `UseCase` es legado, ver §10) | Ninguna |
| **Domain** | `backend/crates/*/src/domain/` | Entidades, agregados y traits de repositorio | `backend/crates/core` |
| **Application** | `backend/crates/*/src/application/` | Casos de uso como structs concretos con `execute` (§10); traits solo para puertos de salida | `domain`, `backend/crates/core` |
| **Infrastructure** | `backend/crates/*/src/infrastructure/` | Repositorios, contenedor DI (`di.rs`), adaptadores externos (Apalis, gRPC clients) | `application`, `domain`, `backend/crates/core` |
| **Entrypoint** | `backend/bin/clickcare/` | Controladores gRPC, orquestación de workers y arranque del proceso | `backend/crates/*` |

**Regla estructural**: las dependencias apuntan **estrictamente hacia adentro**. Una capa jamás importa de una capa exterior.

```
bin/clickcare (Punto de entrada gRPC + orquestación de workers)
  └── crates/*/infrastructure (Repositorios, adaptadores, cableado DI)
        └── crates/*/application (Casos de uso)
              └── crates/*/domain (Entidades y agregados FHIR)
                    └── crates/core (Contratos app_core)
```

Corolarios que se derivan de esta regla y se verifican en compilación:
* La capa de aplicación **no** conoce tipos de infraestructura. Un handler de evento es una función pura (`async fn(Evento) -> Result<(), ClickCareError>`); es la infraestructura quien lo registra en Apalis.
* Cada crate instancia **solo sus propias estructuras**, dentro de su `src/infrastructure/config/mod.rs`. `backend/bin/clickcare` orquesta ciclos de vida, no construye tipos ajenos ni declara sus dependencias (p. ej. `apalis` no figura en `backend/bin/clickcare/Cargo.toml`; la única excepción es `apalis-board`, el tablero de administración).

#### Flujo de una Solicitud a través de las Capas

```mermaid
sequenceDiagram
    autonumber
    actor Client as Cliente / Frontend
    participant gRPC as Adaptador gRPC (bin/clickcare)
    participant DI as Contenedor DI (infrastructure/config/mod.rs)
    participant UseCase as Caso de Uso (Capa de aplicación)
    participant Domain as Entidad / Dominio (Capa de dominio)
    participant Repo as Impl Repositorio (Capa de infraestructura)
    participant DB as Base de Datos PostgreSQL

    Client->>gRPC: Solicitud gRPC (ej. CreateUserRequest)
    gRPC->>DI: Resolver dependencias del Caso de Uso
    DI-->>gRPC: Instancia del UseCase (Arc<CreateUserUseCase>)
    gRPC->>UseCase: execute(Command)
    UseCase->>Domain: User::new(UUID v7, parámetros...)
    Domain-->>UseCase: Ok(Entidad User)
    UseCase->>Repo: repository.save_user(&user)
    Repo->>DB: INSERT INTO user_account ... (SQL)
    DB-->>Repo: Éxito SQL / Filas afectadas
    Repo-->>UseCase: Ok(())
    UseCase-->>gRPC: Ok(CreateUserResponse)
    gRPC-->>Client: Respuesta gRPC (Protobuf)
```

---

### 1.4. Estructura del Cargo Workspace

El `Cargo.toml` raíz declara explícitamente sus miembros. Los contextos acotados aún no
implementados existen como **documentación de diseño** (solo `AGENTS.md`, sin `Cargo.toml`
ni código) y **no** son miembros del workspace hasta que se implementen.

```
backend/
├── Cargo.toml                      # Workspace: members declarados uno a uno
├── proto/api.proto                 # Contrato público de la API (única fuente de verdad)
├── migrations/                     # Migraciones SQL versionadas (refinery), V{n}__desc.sql
├── ddl/clickcare.dbml              # Modelo DBML del esquema (referencia, no se ejecuta)
├── docs/
│   ├── arquitectura_cebolla.md     # Reglas innegociables de la arquitectura cebolla
│   └── use_cases.md                # Casos de uso del ciclo de vida de identidad
├── bin/
│   └── clickcare/                  # Servidor ejecutable (gRPC + gRPC-Web, orquestador)
│       ├── build.rs                # Compilación de proto vía tonic-prost-build
│       ├── src/infrastructure/grpc/
│       └── tests/                  # Pruebas de integración (testcontainers)
└── crates/                         # Un crate por contexto acotado; estado de cada uno en §2
```

Cada crate implementado sigue la misma estructura interna: `src/domain/`, `src/application/`,
`src/infrastructure/`. Agrupar todas las entidades de un contexto acotado en un solo crate
—en lugar de un sub-crate por entidad— evita la sobreingeniería y permite `JOIN` y
transacciones nativas de base de datos dentro del mismo contexto.

---

## 2. Mapa de Documentación y Contextos Acotados

Para consultar la especificación detallada del modelo de dominio y las **reglas de dominio**
de cada contexto acotado, consulta sus guías dedicadas. Las reglas transversales viven en
este archivo (§1.3 y §3); las reglas funcionales de cada dominio viven en su crate.

Leyenda de estado: ✅ implementado · 🚧 andamiaje (miembro del workspace, sin dominio) · 📄 solo diseño (sin `Cargo.toml` ni código).

| Bounded Context               | Crate                           | Estado | Recurso FHIR Mapeado                                                                               | Documentación dedicada                                                     |
|:------------------------------|:--------------------------------|:-------|:---------------------------------------------------------------------------------------------------|:---------------------------------------------------------------------------|
| **Casos de Uso e Identidad**  | N/A                             | —      | Flujos de Identidad y Registro                                                                     | [backend/docs/use_cases.md](docs/use_cases.md)                             |
| **Núcleo Compartido**         | `backend/crates/core`           | ✅     | Value Objects FHIR, `ClickCareError`, eventos                                                      | [backend/crates/core/AGENTS.md](crates/core/AGENTS.md)                     |
| **Identity & Security**       | `backend/crates/user`           | ✅     | `Person` + `User`                                                                                  | [backend/crates/user/AGENTS.md](crates/user/AGENTS.md)                     |
| **Gestión Administrativa**    | `backend/crates/administration` | ✅     | `Patient`, `Practitioner`, `Organization`                                                          | [backend/crates/administration/AGENTS.md](crates/administration/AGENTS.md) |
| **Expediente de Pacientes**   | `backend/crates/patient`        | 🚧     | `Patient` (solapa con `administration`)                                                            | [backend/crates/patient/AGENTS.md](crates/patient/AGENTS.md)               |
| **Clínica**                   | `backend/crates/clinic`         | 🚧     | `Organization` (solapa con `administration`)                                                       | [backend/crates/clinic/AGENTS.md](crates/clinic/AGENTS.md)                 |
| **Administración de Clínica** | `backend/crates/clinic_admin`   | 🚧     | Rol de administrador (solapa con `user.is_owner`)                                                  | [backend/crates/clinic_admin/AGENTS.md](crates/clinic_admin/AGENTS.md)     |
| **Reserva de Citas**          | `backend/crates/scheduling`     | ✅     | `Schedule`, `Slot`, `Appointment`                                                                  | [backend/crates/scheduling/AGENTS.md](crates/scheduling/AGENTS.md)         |
| **Suscripciones**             | `backend/crates/subscription`   | ✅     | N/A: planes, pagos y etapas de cada red                                                            | [backend/crates/subscription/AGENTS.md](crates/subscription/AGENTS.md)     |
| **Operación de la Plataforma**| `backend/crates/platform`       | ✅     | N/A: operadores, administración de clínicas y auditoría                                              | [backend/crates/platform/AGENTS.md](crates/platform/AGENTS.md)             |
| **Escritura de Auditoría**    | `backend/crates/audit_writer`   | ✅     | N/A: infraestructura compartida                                                                    | [backend/crates/audit_writer/AGENTS.md](crates/audit_writer/AGENTS.md)     |
| **Historia Clínica**          | `backend/crates/clinical`       | 📄     | `Encounter`, `Condition`, `AllergyIntolerance`, `CarePlan`, `MedicationRequest`, `Questionnaire`   | [backend/crates/clinical/AGENTS.md](crates/clinical/AGENTS.md)             |
| **Laboratorio e Imágenes**    | `backend/crates/diagnostics`    | 📄     | `ServiceRequest`, `Observation`, `DiagnosticReport`, `ImagingStudy`, `Specimen`                    | [backend/crates/diagnostics/AGENTS.md](crates/diagnostics/AGENTS.md)       |
| **Farmacia e Insumos**        | `backend/crates/pharmacy`       | 📄     | `Medication`, `MedicationDispense`, `MedicationAdministration`, `SupplyRequest` / `SupplyDelivery` | [backend/crates/pharmacy/AGENTS.md](crates/pharmacy/AGENTS.md)             |
| **Aseguradoras y Coberturas** | `backend/crates/coverage`       | 📄     | `Coverage`, `Claim`, `ClaimResponse`, `CoverageEligibilityRequest`                                 | [backend/crates/coverage/AGENTS.md](crates/coverage/AGENTS.md)             |
| **Facturación**               | `backend/crates/billing`        | 📄     | `Account`, `Invoice`, `ChargeItem`                                                                 | [backend/crates/billing/AGENTS.md](crates/billing/AGENTS.md)               |
| **Archivo Legal y Auditoría** | `backend/crates/legal_archive`  | 📄     | `Composition`, `DocumentReference`, `AuditEvent`, `Provenance`                                     | [backend/crates/legal_archive/AGENTS.md](crates/legal_archive/AGENTS.md)   |
| **Notificaciones y Alertas**  | `backend/crates/communication`  | 📄     | `Communication`, `CommunicationRequest`, `Flag`                                                    | [backend/crates/communication/AGENTS.md](crates/communication/AGENTS.md)   |

---

## 3. Reglas Principales y Mandatos Técnicos

1. **Inyección de Dependencias Estricta (DI)**
   * Inyectar dependencias como `Arc<dyn Trait + Send + Sync>`.
   * Nunca instanciar tipos concretos fuera de `src/infrastructure/config/mod.rs` **ni fuera del crate dueño del tipo**: cada contexto acotado construye únicamente sus propias estructuras. Es el compilador —y no la disciplina de quien cablea— el que debe garantizar el límite.
   * El cableado de producción se resuelve **siempre** dentro de `di::new(DBType)`, decidiendo a partir del `DBType`. Está prohibido usar `DIOverrides` para seleccionar una implementación real.
   * `DIOverrides` (campos `Option<Arc<dyn Trait>>`) existe **exclusivamente** para sustituir dependencias por mocks en pruebas, vía `di::new_with_overrides`. Si una dependencia se resuelve por override en producción, la regla está rota.
   * Los tipos genéricos de una librería de infraestructura no cruzan la frontera del crate: se encapsulan detrás de un método del `DI` (p. ej. `DI::run_worker()`), nunca se devuelven al llamador.
   * **Aislamiento transaccional**: la cola de eventos y los repositorios de entidades abren pools independientes. Encolar un evento jamás comparte conexión ni transacción con la persistencia del agregado.

2. **Requerimiento Obligatorio de UUID v7**
   * Todas las Llaves Primarias e IDs de usuario **deben** ser UUID v7 (`Uuid::now_v7()`).
   * Los constructores de dominio validan el cumplimiento de UUID v7 y devuelven `ClickCareError` en formatos inválidos.

3. **Manejo de Errores y Observabilidad**
   * Utilizar `ClickCareError` (`backend/crates/core`) para errores transversales.
   * Utilizar `thiserror` para errores específicos del dominio y propagar con `?`.
   * **Cero `unwrap()` en rutas de producción**.
   * Utilizar macros de `tracing` (`info!`, `warn!`, `error!`), **nunca** usar `println!`.

4. **Scripts y Herramientas**
   * Para automatización, despliegue o scripts auxiliares, **preferir scripts de Nushell (`.nu`)**.

5. **Protobuf API como Única Fuente de Verdad**
   * `backend/proto/api.proto` define todos los endpoints externos. Cualquier cambio en la API debe comenzar actualizando las definiciones `.proto`.

6. **Marca de Commits Generados por Antigravity**
   * Cada vez que se realice un commit con cambios producidos por la IA (**Antigravity**), el mensaje del commit **debe incluir obligatoriamente la marca `[antigravity]`** (por ejemplo: `feat(user): [antigravity] implement user domain model` o en el cuerpo/footer del commit).

7. **Nomenclatura Clara y Descriptiva**
   * Seguir los estándares idiomáticos de Rust: `PascalCase` para tipos y traits, `snake_case` para funciones, variables y módulos, `SCREAMING_SNAKE_CASE` para constantes.
   * Los nombres de variables, funciones y campos **deben ser descriptivos y completos**. Está **estrictamente prohibido** el uso de variables de una sola letra (`e`, `f`, `u`, `r`) o de abreviaturas crípticas formadas por iniciales.
   * Aplica también a los bindings efímeros: usar `|error|`, `|user|`, `|row|` en cierres y `match`, nunca `|e|` ni `|u|`. Toda variable debe comunicar explícitamente su propósito.

8. **Patrón Builder Seguro (`bon`)**
   * Para entidades con campos internos calculados a partir de otros (p. ej. `HumanName.text`), **no derivar `Builder` directamente sobre la struct**: eso permite a un llamador externo construir el objeto saltándose las reglas de cálculo y romper el invariante.
   * En su lugar, aplicar `#[bon::bon]` sobre el bloque `impl` y exponer `#[builder] pub fn builder(...)` que **delegue en el Smart Constructor `new()`**, el único autorizado a calcular los campos derivados.
   * Los getters de solo lectura se autogeneran con `derive_getters::Getters` siguiendo la convención `C-GETTER` de las API Guidelines de Rust; los campos permanecen privados.

9. **Frontera entre DTOs de la API y Entidades de Dominio**
   * Los DTOs de `backend/proto/api.proto` son planos y modelados para el frontend y los proveedores OAuth (`provider_avatar_url`, `id_token`, `provider_id`). Es correcto que lo sean.
   * Los Casos de Uso **deben** mapear explícitamente esos campos planos a Value Objects ricos del dominio FHIR (`Person`, `HumanName`, `ContactPoint`) al entrar a la capa de dominio.
   * **Nunca filtrar estructuras planas de DTOs dentro de entidades de dominio**, ni al revés: una entidad de dominio no se serializa tal cual hacia la API.

10. **Estructura y Contratos de Casos de Uso (`model::*` y struct concreto)**
    * **Sin trait ni alias para casos de uso**: Cada caso de uso es un struct concreto con un método `execute` inherente. No definir `dyn UseCase`, aliases de tipo ni traits por caso de uso. Un trait solo existe para **puertos de salida** (repositorios, publicadores de eventos, servicios externos), que sí tienen implementaciones reales y mocks.
     ```rust
     pub struct CreateUserUseCase {
         pub(crate) user_repository: Arc<dyn UserRepository>,
         pub(crate) event_publisher: Arc<dyn IntegrationEventPublisher>,
     }

     impl CreateUserUseCase {
         pub async fn execute(
             &self,
             command: CreateUserCommand,
         ) -> Result<CreateUserResponse, CreateUserError> { /* ... */ }
     }
     ```
    * **Motivo**: el trait por caso de uso añadía indirección (el IDE no puede saltar a la implementación real desde `di.rs`) sin beneficio, porque ningún caso de uso tiene más de una implementación. Si un adaptador necesita sustituir un caso de uso, se extrae un trait en ese momento.
    * **Agrupación en submódulo `pub mod model`**: Las tres estructuras que definen el contrato de datos del caso de uso deben residir juntas dentro de un submódulo `pub mod model`:
     * `Command`: Struct plano con los parámetros de entrada requeridos para la acción.
     * `Response`: Struct plano con los resultados producidos tras una ejecución exitosa.
     * `Error`: Enum específico del caso de uso derivando `thiserror::Error` (o implementando `From<ClickCareError>`), que modela de forma exhaustiva las fallas esperadas y técnicas.
    * **Inyección en `di.rs`**: El contenedor `DI` expone el caso de uso con su tipo concreto: `pub <nombre>_use_case: Arc<<Nombre>UseCase>`.
    * **Legado**: `crates/administration` (`CreateClinicUseCaseImpl`) aún usa el trait `UseCase` de `core`. Migrarlo a esta convención cuando se toque ese caso de uso.
    * **Consumo e importación limpia**: Los adaptadores externos (controladores gRPC en `bin/clickcare`, workers o tests) consumen el contrato importándolo limpiamente:
     ```rust
     use <crate>::application::<nombre>_usecase::{
         <Nombre>UseCase,
         model::{<Nombre>Command, <Nombre>Response, <Nombre>Error},
     };
     ```
     Las peticiones externas (e.g. `SignUpRequest`) se mapean al `Command` mediante implementaciones de `From` en submódulos `mapper`.

---

### 3.x. Sesión y autorización

Fuente oficial: [`access-control/action-authorization`](../openspec/specs/access-control/action-authorization/spec.md).

* **Sesión**: `SignIn`/`SignUp` devuelven `SessionTokens`; toda operación protegida exige `authorization: Bearer <token de acceso>`. `ClinicApi` y `PatientApi` lo validan con el interceptor de tonic (`infrastructure/grpc/access.rs`, `Authenticator`); `UserApi` mezcla operaciones públicas (`SignUp`, `SignIn`, `RefreshSession`) y protegidas, que llaman a `authenticate` dentro de la operación.
* **Regla única**: `app_core::domain::access::authorize(acción, contexto, objetivo)` es una función pura. Orden de evaluación: rol o membresía → estado de la clínica → datos. Se prueba con un `#[case]` por fila de la matriz.
* **Contexto**: `AccessContextBuilder` arma el `RequestContext` (datos presentes de la cuenta y membresías) con una caché de 5 s que se invalida al cambiar una membresía.
* **Errores**: sin sesión `UNAUTHENTICATED`; sin permiso `PERMISSION_DENIED` (sin listar datos); clínica en estado no válido `FAILED_PRECONDITION` sin detalle; **datos faltantes** `FAILED_PRECONDITION` con un `ActionRequirements` (acción, datos, clínica) codificado en `grpc-status-details-bin`; recurso de otra clínica o ajeno `NOT_FOUND`.
* **Nueva acción protegida**: agregarla a `ProtectedAction` (dominio y proto), a la matriz de `authorize`, a sus datos en `CATALOG`, a su caso de prueba, y llamar a `authorize` en su caso de uso.
* `build_services` (`infrastructure/mod.rs`) cablea todo y lo usan tanto el servidor como el arnés de integración.

## 4. Comandos de Compilación, Pruebas y Desarrollo

```bash
# Verificar compilación en todo el workspace
cargo check --workspace

# Compilar el servidor gRPC
cargo build -p clickcare

# Ejecutar todas las pruebas (unitarias + integración)
cargo test --workspace

# Ejecutar pruebas para una crate específica (ej. user)
cargo test -p user

# Formatear código
cargo fmt --all

# Linter (Modo estricto CI)
cargo clippy --workspace -- -D warnings
```

---

## 5. Guía de Testing

* **Frameworks**: `rstest` para pruebas parametrizadas, `rstest-bdd` (+ `rstest-bdd-macros`) para escenarios BDD en Gherkin, `fake` para generar datos de prueba, `testcontainers` / `testcontainers-modules` para integración contra una base de datos real.
* **Mocks**: definir las implementaciones mock en `crates/<contexto>/src/testing/` (p. ej. `MockUserRepositoryImpl`, feature `test-support`) e inyectarlas vía `DIOverrides` en `config::new_with_overrides`. Ver §3.1: los overrides son **solo** para pruebas.
* **Pruebas unitarias**: en un bloque `#[cfg(test)] mod test { ... }` al final del archivo fuente.
* **Pruebas de integración**: en `tests/` de la crate correspondiente (p. ej. `backend/bin/clickcare/tests/`).
* **Escenarios BDD**: los `.feature` en Gherkin viven en `backend/bin/clickcare/tests/features/`, los bindings en `tests/scenarios/` y las implementaciones de pasos en `tests/steps/`.
* **Nombres de prueba**: `snake_case` descriptivo que enuncie el escenario completo — `sign_up_fails_with_invalid_user_id`, no `test_signup`.
* **Casos parametrizados**: `#[rstest]` con anotaciones `#[case::<etiqueta>]` para que cada escenario quede identificado en la salida.
* **Pruebas asíncronas**: anotar con `#[rstest]` **y** `#[tokio::test]`; usar `#[future(awt)]` para fixtures asíncronos.
* **Estado compartido**: `tokio::sync::OnceCell` para singletons asíncronos en módulos de prueba.
* **Contenedor de Postgres**: hay **uno solo**, `clickcare-test`, levantado vía `testcontainers` sobre Podman y compartido por los procesos de prueba (su URL queda en `$TMPDIR/clickcare_pg_env.txt`). En cada arranque se aplican las mismas migraciones de `backend/migrations/` que usa el servidor (`clickcare::infrastructure::migration::run`). La exclusión mutua al crearlo se resuelve con `flock`. Cada proceso de prueba toma un lock compartido mientras vive, y un vigilante borra el contenedor y la caché cuando termina el último. Para conservarlo y revisarlo a mano: `CLICKCARE_KEEP_TEST_DB=1 cargo test …`; luego se borra con `podman rm -f clickcare-test`.
* **Antes de dar por terminado un cambio**: `cargo fmt --all`, `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace` deben pasar.

---

## 6. Commits y Pull Requests

* **Estilo de commit**: [Conventional Commits](https://www.conventionalcommits.org/) — `feat:`, `fix:`, `chore:`, `test:`, `refactor:`, `docs:`, con el contexto acotado como *scope*.

  ```
  feat(user): [antigravity] add UUID v7 validation to CreateUserUseCase
  fix(user): return AlreadyExists status on duplicate user sign-up
  docs(agents): restore domain rules lost in the modular refactor
  ```
* **Marca obligatoria**: todo commit con cambios producidos por la IA lleva `[antigravity]` (ver §3.6).
* **Alcance**: un commit por cambio lógico. No mezclar refactor y funcionalidad.
* **PRs**: apuntan a la rama `develop`. Incluir qué cambió y por qué, y enlazar el issue `bd` correspondiente.
* **Seguimiento de tareas**: se usa `bd` (beads) para **todo** el seguimiento. No crear listas TODO en markdown.

---

## 7. Entorno e Infraestructura Local

* **Sesión**: `SESSION_SECRET` firma los tokens de sesión (definirla fuera de desarrollo); `SESSION_ACCESS_TTL_SECS` y `SESSION_REFRESH_TTL_SECS` ajustan su vida.
* **Operadores de la plataforma** (`crates/platform`): `PLATFORM_SESSION_SECRET` (mínimo 32 caracteres, distinta de `SESSION_SECRET`) firma sus sesiones y `PLATFORM_TOTP_KEY` (32 bytes en base64) cifra sus segundos factores. Van juntas: sin ninguna, el servidor arranca sin esas APIs; con una sola, no arranca. Se generan con `openssl rand -hex 32` y `openssl rand -base64 32`. `PLATFORM_ALLOWED_HOSTS` lista los hosts que atienden esas APIs (`admin.clickcare.pe`); sin definir, solo responden en `localhost`. El proxy debe conservar el host original. Se compara el host al que se pide la API, no el de la página: el panel debe pedirla a su propio host, no a uno común con las clínicas (`VITE_PLATFORM_API_URL`). Para dar de alta al primer operador:
  1. Definir ambas claves en `backend/.env` y arrancar el servidor una vez, para que aplique las migraciones.
  2. Ejecutar `cargo run -p clickcare -- operator add correo@ejemplo.com` con el correo de su cuenta de Google. El comando muestra **una sola vez** el enlace `otpauth://` para la app de autenticación.
  3. Para retirarlo, `operator disable <correo>`; si pierde su dispositivo, `operator reset-totp <correo>`.
* **Variable requerida**: `DATABASE_URL` (URL de conexión a PostgreSQL), cargada desde `.env` vía `dotenvy`. `PG_URL` se acepta como respaldo. Si ninguna está definida, el DI cae al valor por defecto `postgres://user:password@localhost:5432`.
* **Pooler de conexiones** (Neon con `-pooler`, PgBouncer): puede entregar conexiones con un `search_path` anterior a la última migración.
  * Toasty no califica las tablas de un `Model` con su esquema. En un esquema nuevo no uses `Model`: escribe SQL con el esquema (`platform.operator`), como `scheduling`, `platform` y `subscription`.
  * `user` y `administration` sí usan `Model` y dependen del `search_path` que fija V1. Si tras crear la base responden «relation … does not exist» por el pooler, usa la conexión directa (el host sin `-pooler`).
* **Recordatorios de citas** (`crates/scheduling`):
  * `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASSWORD` y `SMTP_FROM` configuran el correo (lettre, STARTTLS). **Sin `SMTP_HOST` no se envía correo**: los avisos solo se registran en el log, sin datos personales (desarrollo y pruebas).
  * `REMINDER_LEAD_HOURS` (24 por defecto): anticipación del aviso.
  * `REMINDER_MAX_ATTEMPTS` (3): intentos de envío antes de darlo por fallido.
  * `REMINDER_SENDING_TIMEOUT` (5 minutos): un envío que quedó en `SENDING` más tiempo se da por caído y se reenvía (antes repetido que perdido).
* **Aislamiento por organización**: ninguna consulta ni restricción cruza la Organization raíz del dueño (`network_id`). Toda tabla de agenda lleva `network_id` y la exclusión de citas (`EXCLUDE … network_id WITH =`) también: cada organización debe poder vivir en su propia base.
* **Secretos**: **no commitear credenciales**. Usar un `.env.example` como plantilla y mantener `.env` fuera del control de versiones.
* **Servicios locales**: `backend/devops/postgres.yaml` y `backend/devops/tempo.yaml` levantan los servicios; `backend/devops/simulate_telemetry.nu` genera telemetría de prueba.
* **Esquema SQL — migraciones con [refinery](https://docs.rs/refinery)**:
  * Viven en `backend/migrations/` como `V{n}__descripcion.sql` (p. ej. `V3__agregar_genero.sql`). Se embeben en el binario al compilar (`embed_migrations!`) y `clickcare` aplica las pendientes **al arrancar**, antes de construir el DI (`bin/clickcare/src/infrastructure/migration.rs`). Cada migración corre en su propia transacción.
  * El historial está en `public.refinery_schema_history`, separado de `_sqlx_migrations` de apalis.
  * **Nunca edites una migración ya aplicada**: refinery valida su checksum y el arranque falla. Todo cambio va en una migración nueva.
  * Única excepción hasta hoy (2026-11-11): en `V1` se comentaron las tablas legadas `public.clinic`, `public.patient` y `public.patient_search`, y la base de Neon se recreó desde cero. Una base creada antes de esa fecha falla al arrancar por el checksum de `V1`: hay que recrearla (borrar los esquemas `identity`, `administration`, `scheduling`, `apalis`, `clickcare` y las tablas de `public`).
  * Las columnas de clave primaria usan `uuidv7()` como valor por defecto. `backend/ddl/clickcare.dbml` es el modelo de referencia (`schema.dbml` está obsoleto).
  * **Diagrama al día (obligatorio)**: todo cambio de base de datos (tablas, columnas, índices, restricciones o relaciones) actualiza `backend/ddl/clickcare.dbml` en el mismo commit que la migración, incluida la versión que indica su nota («migraciones V1 a V{n}»).
* **Cola de eventos**: el esquema `apalis` lo crean las migraciones embebidas de `apalis-postgres` al construir el DI (`PostgresStorage::setup`). No se versiona en `backend/migrations/`.
* **Servidor** (`bin/clickcare/src/infrastructure/http.rs`): gRPC y gRPC-Web con reflexión, más `GET /health` sin credenciales.
  * `CLICKCARE_HOST` (`127.0.0.1` por defecto) y `CLICKCARE_PORT` (`50051`): dirección de escucha. En un contenedor o detrás de un proxy, `CLICKCARE_HOST=0.0.0.0`.
  * `CORS_ALLOWED_ORIGINS` (`http://localhost:5173` por defecto): orígenes del navegador permitidos, separados por comas; admite `https://*.dominio` para los subdominios de las clínicas. `*` no se acepta. Un origen fuera de la lista no recibe cabeceras CORS y el navegador bloquea la respuesta. Con el proxy de Vite (`bun run dev`) el navegador no hace peticiones cruzadas.
  * `QUEUE_BOARD_USER` y `QUEUE_BOARD_PASSWORD`: el tablero de colas de apalis (`/` y `/api/v1/queues`) exige HTTP Basic con esas credenciales. **Sin ambas, el tablero no se publica** (404).

<!-- BEGIN BEADS INTEGRATION v:1 profile:minimal hash:970c3bf2 -->
## Beads Issue Tracker

This project uses **bd (beads)** for issue tracking. Run `bd prime` to see full workflow context and commands.

### Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work
bd close <id>         # Complete work
```

### Rules

* Use `bd` for ALL task tracking — do NOT use TodoWrite, TaskCreate, or markdown TODO lists
* Run `bd prime` for detailed command reference and session close protocol
* Use `bd remember` for persistent knowledge — do NOT use MEMORY.md files

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See <https://github.com/gastownhall/beads/blob/main/docs/SYNC_CONCEPTS.md> for details and anti-patterns.

## Agent Context Profiles

The managed Beads block is task-tracking guidance, not permission to override repository, user, or orchestrator instructions.

* **Conservative (default)**: Use `bd` for task tracking. Do not run git commits, git pushes, or Dolt remote sync unless explicitly asked. At handoff, report changed files, validation, and suggested next commands.
* **Minimal**: Keep tool instruction files as pointers to `bd prime`; use the same conservative git policy unless active instructions say otherwise.
* **Team-maintainer**: Only when the repository explicitly opts in, agents may close beads, run quality gates, commit, and push as part of session close. A current "do not commit" or "do not push" instruction still wins.

## Session Completion

This protocol applies when ending a Beads implementation workflow. It is subordinate to explicit user, repository, and orchestrator instructions.

1. **File issues for remaining work** - Create beads for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **Handle git/sync by active profile**:

   ```bash
   # Conservative/minimal/default: report status and proposed commands; wait for approval.
   git status

   # Team-maintainer opt-in only, unless current instructions forbid it:
   git pull --rebase
   bd dolt push
   git push
   git status
   ```

5. **Hand off** - Summarize changes, validation, issue status, and any blocked sync/commit/push step

**Critical rules:**
* Explicit user or orchestrator instructions override this Beads block.
* Do not commit or push without clear authority from the active profile or the current user request.
* If a required sync or push is blocked, stop and report the exact command and error.
<!-- END BEADS INTEGRATION -->

<!-- gitnexus:start -->
# GitNexus — Code Intelligence

This project is indexed by GitNexus as **my-health-record** (1171 symbols, 1853 relationships, 80 execution flows). Use the GitNexus MCP tools to understand code, assess impact, and navigate safely.

> Index stale? Run `node .gitnexus/run.cjs analyze` from the project root — it auto-selects an available runner. No `.gitnexus/run.cjs` yet? `npx gitnexus analyze` (npm 11 crash → `npm i -g gitnexus`; #1939).

## Always Do

- **MUST run impact analysis before editing any symbol.** Before modifying a function, class, or method, run `impact({target: "symbolName", direction: "upstream"})` and report the blast radius (direct callers, affected processes, risk level) to the user.
- **MUST run `detect_changes()` before committing** to verify your changes only affect expected symbols and execution flows. For regression review, compare against the default branch: `detect_changes({scope: "compare", base_ref: "master"})`.
- **MUST warn the user** if impact analysis returns HIGH or CRITICAL risk before proceeding with edits.
- When exploring unfamiliar code, use `query({search_query: "concept"})` to find execution flows instead of grepping. It returns process-grouped results ranked by relevance.
- When you need full context on a specific symbol — callers, callees, which execution flows it participates in — use `context({name: "symbolName"})`.
- For security review, `explain({target: "fileOrSymbol"})` lists taint findings (source→sink flows; needs `analyze --pdg`).

## Never Do

- NEVER edit a function, class, or method without first running `impact` on it.
- NEVER ignore HIGH or CRITICAL risk warnings from impact analysis.
- NEVER rename symbols with find-and-replace — use `rename` which understands the call graph.
- NEVER commit changes without running `detect_changes()` to check affected scope.

## Resources

| Resource | Use for |
|----------|---------|
| `gitnexus://repo/my-health-record/context` | Codebase overview, check index freshness |
| `gitnexus://repo/my-health-record/clusters` | All functional areas |
| `gitnexus://repo/my-health-record/processes` | All execution flows |
| `gitnexus://repo/my-health-record/process/{name}` | Step-by-step execution trace |

## CLI

| Task | Read this skill file |
|------|---------------------|
| Understand architecture / "How does X work?" | `.claude/skills/gitnexus/gitnexus-exploring/SKILL.md` |
| Blast radius / "What breaks if I change X?" | `.claude/skills/gitnexus/gitnexus-impact-analysis/SKILL.md` |
| Trace bugs / "Why is X failing?" | `.claude/skills/gitnexus/gitnexus-debugging/SKILL.md` |
| Rename / extract / split / refactor | `.claude/skills/gitnexus/gitnexus-refactoring/SKILL.md` |
| Tools, resources, schema reference | `.claude/skills/gitnexus/gitnexus-guide/SKILL.md` |
| Index, status, clean, wiki CLI commands | `.claude/skills/gitnexus/gitnexus-cli/SKILL.md` |

<!-- gitnexus:end -->
