<script lang="ts">
import { goto } from "$app/navigation";
import {
  authStore,
  clearPendingRegistration,
  setAuthSession,
} from "$entities/session";
import { publicSchedulingApi, SignUpIntent, UserApiError } from "$shared/api";
import { signUpAccount } from "../api/auth.api";
import { LOGIN, MY_CLINICS } from "$shared/config";
import { env } from "$env/dynamic/public";
import {
  generateUuidV7,
  inviteCode,
  rememberInviteCode,
  log,
  parseClinicInput,
  rememberedClinicLink,
  rememberSessionClinic,
} from "$shared/lib";

const pending = $derived($authStore.pendingRegistration);

let email = $state($authStore.pendingRegistration?.email ?? "");
let givenName = $state($authStore.pendingRegistration?.givenName ?? "");
let familyName = $state($authStore.pendingRegistration?.familyName ?? "");
let secondFamilyName = $state("");
let phone = $state("");
let birthDate = $state("");
let address = $state("");
let dni = $state("");
let selectedIntent = $state<SignUpIntent>(SignUpIntent.INTENT_PATIENT);
/** Clínica por cuyo enlace o subdominio llegó la persona (vacío si llegó por el login general). */
const arrivedFromClinic = rememberedClinicLink();
/** Enlace (subdominio) de la clínica existente a la que pide entrar el personal. */
let clinicLink = $state(arrivedFromClinic);
/** Código de invitación, ya puesto si llegó por un enlace de invitación. */
let code = $state(inviteCode());
/** El médico elige entre unirse a una clínica por su enlace o crear la suya. */
let practitionerPath = $state<"join" | "create">("join");

const isReceptionist = $derived(selectedIntent === SignUpIntent.INTENT_RECEPTIONIST);
const isPractitioner = $derived(selectedIntent === SignUpIntent.INTENT_PRACTITIONER);
/** Abre su propia clínica: el dueño siempre; el médico si lo elige. */
const createsClinic = $derived(
  selectedIntent === SignUpIntent.INTENT_CLINIC_OWNER ||
    (isPractitioner && practitionerPath === "create"),
);
const asksForClinic = $derived(
  isReceptionist || (isPractitioner && practitionerPath === "join"),
);

/** Acepta el nombre, el enlace `/c/<nombre>`, el subdominio o el dominio propio. */
async function subdomainOf(link: string): Promise<string> {
  const parsed = parseClinicInput(link, baseDomain);
  if (!parsed) return "";
  if ("subdomain" in parsed) return parsed.subdomain;
  try {
    return (await publicSchedulingApi.findClinicByDomain(parsed.domain)).subdomain;
  } catch (error) {
    log.info("Sin clínica para el dominio", parsed.domain, error);
    return "";
  }
}
const baseDomain = env.PUBLIC_APP_DOMAIN || "clickcare.com";
let isSubmitting = $state(false);
let errorMessage = $state<string | null>(null);

$effect(() => {
  if (pending) {
    if (!email && pending.email) email = pending.email;
    if (!givenName && pending.givenName) givenName = pending.givenName;
    if (!familyName && pending.familyName) familyName = pending.familyName;
  }
});

const handleCancel = async () => {
  clearPendingRegistration();
  await goto(LOGIN);
};

const handleSignUpSubmit = async (event: Event) => {
  event.preventDefault();
  errorMessage = null;

  const trimmedEmail = email.trim();
  const trimmedGivenName = givenName.trim();
  const trimmedPhone = phone.trim();
  const trimmedBirthDate = birthDate.trim();
  const trimmedDni = dni.trim();

  if (!trimmedEmail || !trimmedGivenName || !trimmedPhone || !trimmedBirthDate) {
    errorMessage =
      "Por favor completa los campos obligatorios (nombres, correo, teléfono y fecha de nacimiento).";
    return;
  }
  const clinicSubdomain = await subdomainOf(clinicLink);
  if (asksForClinic && clinicLink.trim() && !clinicSubdomain) {
    errorMessage = "No existe una clínica con ese enlace. Revísalo con la clínica.";
    return;
  }
  // La cuenta queda en la organización de la clínica por cuyo enlace entró (el personal
  // la escribe; el paciente llega desde `/c/<subdominio>`). Quien crea su clínica nace
  // con su propia organización.
  const organizationLink = createsClinic
    ? ""
    : (asksForClinic && clinicSubdomain) || rememberedClinicLink();
  if (asksForClinic && clinicSubdomain && (!familyName.trim() || !trimmedDni)) {
    errorMessage =
      "Para pedir entrar a una clínica indica tu apellido paterno y tu DNI: la clínica los revisa para aprobar tu ingreso.";
    return;
  }

  isSubmitting = true;
  const idToken = pending?.idToken ?? "local-dev-token";
  const providerId = pending?.providerId ?? "google.com";
  const userId = generateUuidV7();

  try {
    const response = await signUpAccount({
      idToken,
      userId,
      providerId,
      providerName: "Google",
      providerAvatarUrl: pending?.picture,
      email: trimmedEmail,
      identifier:
        trimmedDni.length > 0
          ? {
              identifierType: {
                oneofKind: "dni",
                dni: trimmedDni,
              },
            }
          : undefined,
      givenName: trimmedGivenName,
      familyName: familyName.trim() || undefined,
      secondFamilyName: secondFamilyName.trim() || undefined,
      phone: trimmedPhone,
      address: address.trim(),
      birthDate: trimmedBirthDate,
      displayName: `${trimmedGivenName} ${familyName.trim()}`.trim(),
      createClinic: createsClinic,
      intent: selectedIntent,
      // El personal que indica una clínica queda en la organización de esa clínica.
    }, organizationLink || undefined);

    log.info("Registro progresivo completado exitosamente:", response.userId);
    if (!response.session) {
      throw new Error("El servidor no abrió la sesión tras el registro.");
    }
    // El personal que indicó una clínica sigue en «Mis clínicas», donde se envía su
    // solicitud de ingreso y queda a la espera de que el dueño la apruebe. El médico que
    // creó la suya también va allí, a configurarla.
    // Con código entra directo: no se pide el ingreso.
    const invitation = asksForClinic ? code.trim() : "";
    rememberInviteCode(invitation);
    const redirectTo = invitation
      ? MY_CLINICS
      : asksForClinic && clinicSubdomain
        ? `${MY_CLINICS}?solicitar=${encodeURIComponent(clinicSubdomain)}&rol=${
            isReceptionist ? "recepcionista" : "medico"
          }`
        : isPractitioner && createsClinic
          ? MY_CLINICS
          : undefined;
    rememberSessionClinic(organizationLink);
    setAuthSession(response.session, trimmedGivenName, redirectTo);
  } catch (error) {
    log.error("Error al registrar usuario:", error);
    if (error instanceof UserApiError && error.code === "ALREADY_EXISTS") {
      errorMessage =
        "El correo o documento ingresado ya está registrado en esta organización: inicia sesión.";
    } else if (error instanceof UserApiError && error.code === "NOT_FOUND" && clinicSubdomain) {
      errorMessage = "No existe una clínica con ese enlace. Revísalo con la clínica.";
    } else {
      errorMessage =
        error instanceof Error
          ? error.message
          : "No se pudo completar el registro.";
    }
  } finally {
    isSubmitting = false;
  }
};
</script>

<div class="max-w-lg mx-auto">
  <div class="flex items-center gap-4 mb-6">
    {#if pending?.picture}
      <img
        alt="Avatar de Google"
        class="w-12 h-12 rounded-full border border-gray-200"
        src={pending.picture}
      />
    {/if}
    <div>
      <h1 class="text-2xl font-semibold text-gray-900">Completa tu Registro</h1>
      <p class="text-sm text-gray-600">
        Valida tus datos para activar tu cuenta en la plataforma.
      </p>
    </div>
  </div>

  {#if errorMessage}
    <div class="mb-4 p-3 rounded-md bg-red-50 border border-red-200 text-sm text-red-700">
      {errorMessage}
    </div>
  {/if}

  <form class="space-y-4" onsubmit={handleSignUpSubmit}>
    <div>
      <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-intent">
        ¿Cómo usarás la plataforma? *
      </label>
      <select
        bind:value={selectedIntent}
        class="w-full rounded-md border border-gray-300 px-3 py-2 text-gray-900 focus:border-cyan-600 focus:outline-none"
        id="signup-intent"
      >
        <option value={SignUpIntent.INTENT_PATIENT}>Paciente</option>
        <option value={SignUpIntent.INTENT_PRACTITIONER}>Profesional de Salud (Médico / Especialista)</option>
        <option value={SignUpIntent.INTENT_RECEPTIONIST}>Recepcionista de una clínica existente</option>
        <option value={SignUpIntent.INTENT_CLINIC_OWNER}>Dueño / Fundador de una clínica nueva</option>
      </select>
    </div>

    {#if isPractitioner}
      <fieldset>
        <legend class="block text-sm font-medium text-gray-700 mb-1">
          ¿Dónde atenderás? *
        </legend>
        <div class="grid grid-cols-1 gap-2 sm:grid-cols-2">
          <label
            class="flex cursor-pointer items-start gap-2 rounded-md border px-3 py-2 text-sm {practitionerPath ===
            'join'
              ? 'border-cyan-600 bg-cyan-50'
              : 'border-gray-300'}"
          >
            <input
              bind:group={practitionerPath}
              class="mt-0.5"
              name="signup-practitioner-path"
              type="radio"
              value="join"
            />
            <span>
              <span class="block font-medium text-gray-900">Unirme a una clínica</span>
              <span class="block text-xs text-gray-500">Con el enlace que te pasó la clínica.</span>
            </span>
          </label>
          <label
            class="flex cursor-pointer items-start gap-2 rounded-md border px-3 py-2 text-sm {practitionerPath ===
            'create'
              ? 'border-cyan-600 bg-cyan-50'
              : 'border-gray-300'}"
          >
            <input
              bind:group={practitionerPath}
              class="mt-0.5"
              name="signup-practitioner-path"
              type="radio"
              value="create"
            />
            <span>
              <span class="block font-medium text-gray-900">Crear mi propia clínica</span>
              <span class="block text-xs text-gray-500">
                Quedas como dueño; la configuras después en «Mis clínicas».
              </span>
            </span>
          </label>
        </div>
      </fieldset>
    {/if}

    {#if asksForClinic}
      <div>
        <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-clinic">
          Enlace de la clínica

        </label>
        <input
          bind:value={clinicLink}
          class="w-full rounded-md border border-gray-300 px-3 py-2 text-gray-900 focus:border-cyan-600 focus:outline-none"
          id="signup-clinic"
          placeholder="san-borja"
          type="text"
        />
        <p class="mt-1 text-xs text-gray-500">
          {#if isReceptionist}
            La recepción no crea clínicas: entras a una que ya existe.
          {/if}
          {#if arrivedFromClinic && clinicLink.trim() === arrivedFromClinic}
            Es la clínica por la que llegaste.
          {/if}
          Pides entrar y el dueño o un administrador aprueba tu ingreso. Si te invitaron por
          correo, déjalo vacío: verás la invitación en «Mis clínicas».
        </p>
      </div>

      <div>
        <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-code">
          Código de invitación (opcional)
        </label>
        <input
          bind:value={code}
          class="w-full rounded-md border border-gray-300 px-3 py-2 font-mono uppercase text-gray-900 focus:border-cyan-600 focus:outline-none"
          id="signup-code"
          placeholder="XXXX-XXXX"
          type="text"
        />
      </div>
    {/if}

    <div>
      <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-email">
        Correo electrónico *
      </label>
      <input
        bind:value={email}
        class="w-full rounded-md border border-gray-300 bg-gray-50 px-3 py-2 text-gray-900 focus:border-cyan-600 focus:outline-none"
        id="signup-email"
        required
        type="email"
      />
    </div>

    <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
      <div>
        <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-given-name">
          Nombres *
        </label>
        <input
          bind:value={givenName}
          class="w-full rounded-md border border-gray-300 px-3 py-2 text-gray-900 focus:border-cyan-600 focus:outline-none"
          id="signup-given-name"
          required
          type="text"
        />
      </div>

      <div>
        <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-family-name">
          Primer apellido
        </label>
        <input
          bind:value={familyName}
          class="w-full rounded-md border border-gray-300 px-3 py-2 text-gray-900 focus:border-cyan-600 focus:outline-none"
          id="signup-family-name"
          type="text"
        />
      </div>
    </div>

    <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
      <div>
        <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-second-family-name">
          Segundo apellido (opcional)
        </label>
        <input
          bind:value={secondFamilyName}
          class="w-full rounded-md border border-gray-300 px-3 py-2 text-gray-900 focus:border-cyan-600 focus:outline-none"
          id="signup-second-family-name"
          type="text"
        />
      </div>

      <div>
        <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-dni">
          DNI (opcional en registro inicial)
        </label>
        <input
          bind:value={dni}
          class="w-full rounded-md border border-gray-300 px-3 py-2 text-gray-900 focus:border-cyan-600 focus:outline-none"
          id="signup-dni"
          maxlength="8"
          placeholder="8 dígitos"
          type="text"
        />
      </div>
    </div>

    <div class="grid grid-cols-1 gap-4 sm:grid-cols-2">
      <div>
        <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-phone">
          Teléfono de contacto *
        </label>
        <input
          bind:value={phone}
          class="w-full rounded-md border border-gray-300 px-3 py-2 text-gray-900 focus:border-cyan-600 focus:outline-none"
          id="signup-phone"
          placeholder="+51 999 888 777"
          required
          type="tel"
        />
      </div>

      <div>
        <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-birth-date">
          Fecha de nacimiento *
        </label>
        <input
          bind:value={birthDate}
          class="w-full rounded-md border border-gray-300 px-3 py-2 text-gray-900 focus:border-cyan-600 focus:outline-none"
          id="signup-birth-date"
          required
          type="date"
        />
      </div>
    </div>

    <div>
      <label class="block text-sm font-medium text-gray-700 mb-1" for="signup-address">
        Dirección (opcional)
      </label>
      <input
        bind:value={address}
        class="w-full rounded-md border border-gray-300 px-3 py-2 text-gray-900 focus:border-cyan-600 focus:outline-none"
        id="signup-address"
        type="text"
      />
    </div>

    <div class="pt-4 flex items-center justify-end gap-3">
      <button
        class="rounded-md border border-gray-300 px-4 py-2 text-sm font-medium text-gray-700 hover:bg-gray-50"
        onclick={handleCancel}
        type="button"
      >
        Volver al Login
      </button>
      <button
        class="rounded-md bg-cyan-600 px-5 py-2 text-sm font-medium text-white hover:bg-cyan-700 disabled:opacity-50"
        disabled={isSubmitting}
        type="submit"
      >
        {isSubmitting ? "Registrando..." : "Crear cuenta"}
      </button>
    </div>
  </form>
</div>
