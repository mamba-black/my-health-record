<script lang="ts">
import { onMount } from "svelte";
import { goto } from "$app/navigation";
import {
  setAuthSession,
  setPendingRegistration,
  verifyClinicMembership,
} from "$entities/session";
import { fieldList, ROLE_HABITUAL_PURPOSE } from "$entities/profile";
import {
  publicSchedulingApi,
  type SessionTokens,
  type SignInResponse,
  UserApiError,
} from "$shared/api";
import { signInWithGoogle } from "../api/auth.api";
import { COMPLETE_PROFILE, GOOGLE_CLIENT_ID, PORTAL, SIGNUP } from "$shared/config";
import {
  clinicSubdomainFromHost,
  decodeGoogleJwt,
  log,
  parseClinicInput,
  rememberClinicLink,
  rememberedClinicLink,
} from "$shared/lib";
import { env } from "$env/dynamic/public";

interface GoogleCredentialResponse {
  credential?: string;
  select_by?: string;
}

interface GoogleAccountsId {
  initialize: (config: {
    client_id: string;
    callback: (response: GoogleCredentialResponse) => void;
    use_fedcm_for_prompt?: boolean;
    use_fedcm_for_button?: boolean;
  }) => void;
  prompt: () => void;
  renderButton: (
    parent: HTMLElement,
    options: {
      theme?: "outline" | "filled_blue" | "filled_black";
      size?: "large" | "medium" | "small";
      type?: "standard" | "icon";
      text?: "signin_with" | "signup_with" | "continue_with" | "signin";
      shape?: "rectangular" | "pill" | "circle" | "square";
    },
  ) => void;
}

type WindowWithGoogle = Window & {
  google?: {
    accounts?: {
      id?: GoogleAccountsId;
    };
  };
};

interface IncompleteAccount {
  session: SessionTokens;
  displayName: string;
  account: SignInResponse;
  claims: ReturnType<typeof decodeGoogleJwt>;
}

const getGoogleId = (): GoogleAccountsId | undefined =>
  (window as WindowWithGoogle).google?.accounts?.id;

type LoginRole = "patient" | "clinic";

let { initialRole = "patient" }: { initialRole?: LoginRole } = $props();

let role = $state<LoginRole>("patient");
const baseDomain = env.PUBLIC_APP_DOMAIN || "clickcare.com";

// Si el host dice la clínica (subdominio o dominio propio) no hay nada que preguntar.
let hostClinic = $state("");
let clinicText = $state("");
let unknownClinic = $state(false);
let email = $state("");
let password = $state("");
let googleButtonContainer: HTMLDivElement | undefined = $state();
let gisLoaded = $state(false);
let isSubmitting = $state(false);
let errorMessage = $state<string | null>(null);
let incompleteAccount = $state<IncompleteAccount | null>(null);

$effect(() => {
  role = initialRole;
});

// Aviso según el rol: qué falta para su acción habitual (confirmar citas, activar su
// perfil médico o su clínica). Siempre se puede ignorar.
const missingMessage = $derived.by(() => {
  if (!incompleteAccount) return "";
  const missing = incompleteAccount.account.missingFields;
  const purpose = ROLE_HABITUAL_PURPOSE[incompleteAccount.account.preferredRole];
  return `Te falta registrar: ${fieldList(missing)}. ${missing.length > 1 ? "Los" : "Lo"} necesitarás para ${purpose}.`;
});

const handleGoogleCredentialResponse = async (
  response: GoogleCredentialResponse,
) => {
  if (!response.credential) {
    log.error("No credential received from Google GIS", response);
    errorMessage = "No se pudo obtener la credencial de Google.";
    return;
  }

  const idToken = response.credential;
  const claims = decodeGoogleJwt(idToken);
  log.info("Google GIS/FedCM JWT credential received", claims?.email);

  errorMessage = null;
  let clinic = hostClinic;
  if (!clinic && !unknownClinic) {
    if (clinicText.trim()) {
      const parsed = parseClinicInput(clinicText, baseDomain);
      if (parsed && "subdomain" in parsed) {
        clinic = parsed.subdomain;
      } else if (parsed) {
        clinic = await findByDomain(parsed.domain);
      }
      if (!clinic) {
        errorMessage = "No encontramos esa clínica. Revisa el nombre o el enlace.";
        return;
      }
    } else if (role === "clinic") {
      errorMessage = "Escribe tu clínica antes de continuar.";
      return;
    }
  }
  isSubmitting = true;

  try {
    const result = await signInWithGoogle(idToken, clinic || undefined);
    if (clinic) rememberClinicLink(clinic);

    const displayName =
      result.givenName || claims?.given_name || claims?.name || result.email;

    if (!result.session) {
      throw new Error("El servidor no abrió la sesión.");
    }

    if (role === "clinic") {
      const hasMembership = await verifyClinicMembership(result.session);
      if (!hasMembership) {
        errorMessage =
          "Tu cuenta no tiene el rol ni membresías en ninguna clínica. Inicia sesión como paciente.";
        return;
      }
    }

    if (result.missingFields.length > 0) {
      incompleteAccount = { session: result.session, displayName, account: result, claims };
      return;
    }

    setAuthSession(
      result.session,
      displayName,
      role === "patient" ? PORTAL : undefined,
    );
  } catch (error) {
    if (error instanceof UserApiError && error.code === "NOT_FOUND") {
      log.info(
        "Usuario no encontrado en la red clínica; redirigiendo a /signup para perfilado progresivo",
      );
      setPendingRegistration({
        idToken,
        email: claims?.email ?? "",
        givenName: claims?.given_name ?? claims?.name ?? "",
        familyName: claims?.family_name,
        picture: claims?.picture,
        providerId: "google.com",
      });
      if (clinic) rememberClinicLink(clinic);
      await goto(SIGNUP);
      return;
    }

    log.error("Error durante la validación de usuario con Google:", error);
    if (error instanceof UserApiError && error.code === "FAILED_PRECONDITION" && !clinic) {
      errorMessage =
        "Tu correo está en varias clínicas. Escribe la tuya y vuelve a intentarlo.";
      return;
    }
    errorMessage =
      error instanceof Error
        ? error.message
        : "No se pudo validar tu cuenta con el servidor.";
  } finally {
    isSubmitting = false;
  }
};

const findByDomain = async (domain: string): Promise<string> => {
  try {
    return (await publicSchedulingApi.findClinicByDomain(domain)).subdomain;
  } catch (error) {
    log.info("Sin clínica para el dominio", domain, error);
    return "";
  }
};

const detectClinic = async () => {
  const host = window.location.hostname.toLowerCase().replace(/^www\./, "");
  hostClinic = clinicSubdomainFromHost(host, baseDomain);
  if (hostClinic) return;
  // Un host con punto que no es el principal puede ser el dominio propio de una clínica.
  if (host.includes(".") && host !== baseDomain && !/^[\d.]+$/.test(host)) {
    hostClinic = await findByDomain(host);
    if (hostClinic) return;
  }
  clinicText = rememberedClinicLink();
};

onMount(() => {
  void detectClinic();

  const initGoogleGis = () => {
    const googleId = getGoogleId();
    if (!googleId) return;

    googleId.initialize({
      client_id: GOOGLE_CLIENT_ID,
      callback: handleGoogleCredentialResponse,
      use_fedcm_for_prompt: true,
      use_fedcm_for_button: true,
    });

    if (googleButtonContainer) {
      googleId.renderButton(googleButtonContainer, {
        theme: "outline",
        size: "large",
        text: "continue_with",
        shape: "rectangular",
      });
    }
    gisLoaded = true;
  };

  if (getGoogleId()) {
    initGoogleGis();
    return;
  }

  const script = document.createElement("script");
  script.src = "https://accounts.google.com/gsi/client";
  script.async = true;
  script.defer = true;
  script.onload = initGoogleGis;
  script.onerror = () => {
    log.error("Failed to load Google Identity Services script");
  };
  document.head.appendChild(script);
});

const ignoreMissingData = () => {
  if (!incompleteAccount) return;
  setAuthSession(
    incompleteAccount.session,
    incompleteAccount.displayName,
    role === "patient" ? PORTAL : undefined,
  );
};

const completeMissingData = () => {
  if (!incompleteAccount) return;
  const { session, displayName, account, claims } = incompleteAccount;
  setAuthSession(session, displayName, COMPLETE_PROFILE);
  // Lo que Google ya sabe sirve para precargar el formulario.
  setPendingRegistration({
    idToken: "",
    email: account.email,
    givenName: account.givenName || claims?.given_name || claims?.name || "",
    familyName: account.familyName || claims?.family_name,
    picture: claims?.picture,
    providerId: "google.com",
  });
};

const handleGooglePromptFallback = () => {
  const googleId = getGoogleId();
  if (googleId) {
    googleId.prompt();
  } else {
    errorMessage =
      "El servicio de Google aún no está disponible o fue bloqueado por el navegador.";
  }
};

const loginHandler = (event: Event) => {
  event.preventDefault();
  errorMessage = null;
  // El servidor aún no autentica con contraseña (`tus`): no se abre ninguna sesión.
  errorMessage = "El inicio de sesión con contraseña aún no está disponible. Usa Google.";
};
</script>

<div class="w-full">
  <!-- Selector interno de rol (Paciente vs Clínica) -->
  <div class="flex p-1 rounded-xl bg-slate-100 mb-5 text-xs font-semibold">
    <button
      type="button"
      onclick={() => (role = "patient")}
      class="flex-1 py-2 rounded-lg transition-all cursor-pointer {role === 'patient'
        ? 'bg-white text-blue-600 shadow-2xs'
        : 'text-slate-600 hover:text-slate-900'}"
    >
      Acceso Paciente
    </button>
    <button
      type="button"
      onclick={() => (role = "clinic")}
      class="flex-1 py-2 rounded-lg transition-all cursor-pointer {role === 'clinic'
        ? 'bg-white text-indigo-600 shadow-2xs'
        : 'text-slate-600 hover:text-slate-900'}"
    >
      Acceso Institucional
    </button>
  </div>

  <h1 class="text-xl font-extrabold text-slate-900">
    {role === "patient" ? "Portal del Paciente" : "Portal Institucional & Médicos"}
  </h1>
  <p class="text-xs text-slate-500 mt-1">
    {role === "patient"
      ? "Accede a tus recetas, resultados de laboratorio y resumen médico IPS."
      : "Indica tu clínica e inicia sesión con tu cuenta."}
  </p>

  {#if errorMessage}
    <div class="mt-4 p-3 rounded-xl bg-red-50 border border-red-200 text-xs text-red-700">
      {errorMessage}
    </div>
  {/if}

  {#if isSubmitting}
    <div class="mt-4 p-3 rounded-xl bg-blue-50 border border-blue-200 text-xs text-blue-800">
      Verificando tu cuenta con Google...
    </div>
  {/if}

  <form onsubmit={loginHandler} class="mt-5 space-y-4">
    {#if !hostClinic}
      <div>
        <label for="login-clinic" class="block text-xs font-semibold text-slate-700 mb-1">
          {role === "clinic" ? "Tu clínica" : "Tu clínica (opcional)"}
        </label>
        <input
          id="login-clinic"
          bind:value={clinicText}
          disabled={unknownClinic}
          type="text"
          autocomplete="off"
          placeholder="miclinica o miclinica.com"
          class="w-full rounded-xl border border-slate-300 px-3.5 py-2.5 text-sm text-slate-800 focus:outline-none focus:ring-2 focus:ring-indigo-500 disabled:bg-slate-100"
        />
        {#if role === "clinic"}
          <label class="mt-2 flex items-center gap-2 text-xs text-slate-600">
            <input type="checkbox" bind:checked={unknownClinic} />
            No sé el enlace de mi clínica
          </label>
        {/if}
      </div>
    {/if}

    <div>
      <label for="email" class="block text-xs font-semibold text-slate-700 mb-1">
        {role === "patient"
          ? "Correo electrónico o Documento de Identidad"
          : "Correo institucional o Colegiatura Médica"}
      </label>
      <input
        bind:value={email}
        autocomplete="email"
        id="email"
        name="email"
        placeholder={role === "patient" ? "elena.rojas@clickcare.com" : "dr.paredes@clinicasanlucas.com"}
        type="text"
        class="w-full rounded-xl border border-slate-300 px-3.5 py-2.5 text-sm text-slate-800 focus:outline-none focus:ring-2 {role === 'patient'
          ? 'focus:ring-blue-500'
          : 'focus:ring-indigo-500'}"
      />
    </div>

    <div>
      <label for="password" class="block text-xs font-semibold text-slate-700 mb-1">
        Contraseña
      </label>
      <input
        bind:value={password}
        autocomplete="current-password"
        id="password"
        name="password"
        placeholder="••••••••••••"
        type="password"
        class="w-full rounded-xl border border-slate-300 px-3.5 py-2.5 text-sm text-slate-800 focus:outline-none focus:ring-2 {role === 'patient'
          ? 'focus:ring-blue-500'
          : 'focus:ring-indigo-500'}"
      />
    </div>

    <button
      disabled={isSubmitting}
      type="submit"
      class="w-full py-2.5 rounded-xl text-white text-sm font-semibold shadow-sm transition-colors disabled:opacity-50 cursor-pointer {role === 'patient'
        ? 'bg-blue-600 hover:bg-blue-700'
        : 'bg-indigo-600 hover:bg-indigo-700'}"
    >
      {role === "patient" ? "Entrar a Mi Historial Clínico" : "Ingresar a Consola Clínica"}
    </button>
  </form>

  <div class="relative my-5">
    <div class="absolute inset-0 flex items-center" aria-hidden="true">
      <div class="w-full border-t border-slate-200"></div>
    </div>
    <div class="relative flex justify-center text-xs">
      <span class="bg-white px-2.5 text-slate-400">o continúa con</span>
    </div>
  </div>

  <div class="w-full flex flex-col items-center justify-center">
    <div bind:this={googleButtonContainer} class="flex justify-center"></div>

    {#if !gisLoaded}
      <button
        onclick={handleGooglePromptFallback}
        type="button"
        class="w-full flex items-center justify-center bg-white border border-slate-300 rounded-xl shadow-2xs px-4 py-2.5 text-sm font-semibold text-slate-700 hover:bg-slate-50 focus:outline-none focus:ring-2 focus:ring-offset-2 focus:ring-blue-500 cursor-pointer"
      >
        <span>Continue with Google</span>
      </button>
    {/if}
  </div>
</div>

{#if incompleteAccount}
  <div class="fixed inset-0 z-50 flex items-center justify-center bg-slate-900/50 p-4">
    <div
      aria-labelledby="missing-data-title"
      aria-modal="true"
      class="w-full max-w-md rounded-2xl bg-white p-6 shadow-lg"
      role="alertdialog"
    >
      <h2 class="text-lg font-semibold text-gray-900" id="missing-data-title">
        Te faltan algunos datos
      </h2>
      <p class="mt-3 p-3 rounded-md bg-amber-50 border border-amber-200 text-sm text-amber-800">
        {missingMessage}
      </p>
      <div class="pt-5 flex items-center justify-end gap-3">
        <button
          class="rounded-md border border-gray-300 px-4 py-2 text-sm font-medium text-gray-700 hover:bg-gray-50"
          onclick={ignoreMissingData}
          type="button"
        >
          Ignorar
        </button>
        <button
          class="rounded-md bg-cyan-600 px-5 py-2 text-sm font-medium text-white hover:bg-cyan-700"
          onclick={completeMissingData}
          type="button"
        >
          Completar ahora
        </button>
      </div>
    </div>
  </div>
{/if}
