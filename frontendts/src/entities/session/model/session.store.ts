import { derived, writable } from "svelte/store";
import { browser } from "$app/environment";
import { goto } from "$app/navigation";
import { base } from "$app/paths";
import { page } from "$app/state";
import {
  ClinicStatus,
  type Membership,
  MembershipRole,
  MembershipStatus,
  onSessionExpired,
  type ProfileRequirements,
  Role,
  type SessionInput,
  sessionTokens,
  userApi,
  ServiceRestriction,
} from "$shared/api";
import { isAdminPath, LOGIN, MY_CLINICS, type Page, PORTAL } from "$shared/config";
import { inviteCode, log, rememberSessionClinic, takeReturnToClinic } from "$shared/lib";

export interface PendingRegistration {
  idToken: string;
  email: string;
  givenName: string;
  familyName?: string;
  secondFamilyName?: string;
  dni?: string;
  phone?: string;
  birthDate?: string;
  address?: string;
  picture?: string;
  providerId: string;
}

export interface AuthState {
  isAuthenticated: boolean;
  token: string | null;
  user: string | null;
  pendingRegistration: PendingRegistration | null;
}

const PENDING_REGISTRATION_STORAGE_KEY = "auth_pending_registration";

const initialAuth: AuthState = {
  isAuthenticated: false,
  token: null,
  user: null,
  pendingRegistration: null,
};

if (browser) {
  const stored = sessionTokens.get();
  const storedUser = localStorage.getItem("auth_user");
  if (stored) {
    initialAuth.isAuthenticated = true;
    initialAuth.token = stored.accessToken;
    initialAuth.user = storedUser;
  }

  const storedPending = sessionStorage.getItem(PENDING_REGISTRATION_STORAGE_KEY);
  if (storedPending) {
    try {
      initialAuth.pendingRegistration = JSON.parse(
        storedPending,
      ) as PendingRegistration;
    } catch {
      sessionStorage.removeItem(PENDING_REGISTRATION_STORAGE_KEY);
    }
  }
}

export const authStore = writable<AuthState>(initialAuth);

export const setPendingRegistration = (
  pendingRegistration: PendingRegistration,
) => {
  if (browser) {
    sessionStorage.setItem(
      PENDING_REGISTRATION_STORAGE_KEY,
      JSON.stringify(pendingRegistration),
    );
  }
  authStore.update((currentState) => ({
    ...currentState,
    pendingRegistration,
  }));
};

export const clearPendingRegistration = () => {
  if (browser) {
    sessionStorage.removeItem(PENDING_REGISTRATION_STORAGE_KEY);
  }
  authStore.update((currentState) => ({
    ...currentState,
    pendingRegistration: null,
  }));
};

/** Abre la sesión con los tokens que emitió el backend y navega. */
export const setAuthSession = (
  session: SessionInput,
  user: string | null = null,
  redirectTo?: string,
) => {
  sessionTokens.save(session);
  if (browser) {
    if (user) {
      localStorage.setItem("auth_user", user);
    } else {
      localStorage.removeItem("auth_user");
    }
    sessionStorage.removeItem(PENDING_REGISTRATION_STORAGE_KEY);
  }
  authStore.set({
    isAuthenticated: true,
    token: session.accessToken,
    user,
    pendingRegistration: null,
  });
  void loadProfileContext();

  const previousPage = page.state as Partial<Page> | undefined;
  log.debug(`AuthService: previous path ${previousPage?.path}`);

  const targetPath = previousPage?.path;
  const url = targetPath
    ? targetPath.startsWith(base)
      ? targetPath
      : `${base}${targetPath}`
    : `${base}/`;

  // Una reserva a medias manda sobre el destino habitual (portal o inicio).
  const booking = !redirectTo || redirectTo === PORTAL ? takeReturnToClinic() : "";
  // Quien llegó con un código de invitación lo canjea en «Mis clínicas».
  const destination = booking
    ? `${base}/c/${booking}`
    : inviteCode()
      ? MY_CLINICS
      : (redirectTo ?? url);
  log.debug(`AuthService: redirecting to ${destination}`);
  goto(destination);
};

export const clearAuth = () => {
  sessionTokens.clear();
  rememberSessionClinic("");
  profileContext.set(null);
  if (browser) {
    localStorage.removeItem("auth_user");
    sessionStorage.removeItem(PENDING_REGISTRATION_STORAGE_KEY);

    const win = window as Window & {
      google?: {
        accounts?: {
          id?: {
            disableAutoSelect?: () => void;
          };
        };
      };
    };
    win.google?.accounts?.id?.disableAutoSelect?.();
    navigator.credentials?.preventSilentAccess?.().catch(() => {});
  }

  authStore.set({
    isAuthenticated: false,
    token: null,
    user: null,
    pendingRegistration: null,
  });
  log.info("Sesión cerrada correctamente");
  // El panel de operadores no depende de esta sesión: su vencimiento no lo interrumpe.
  if (!isAdminPath(window.location.pathname)) goto(LOGIN);
};

/** Actualiza el nombre que se muestra del usuario de la sesión. */
export const setSessionUser = (user: string) => {
  if (browser) localStorage.setItem("auth_user", user);
  authStore.update((state) => ({ ...state, user }));
};

/** Rol preferido, membresías y requisitos de datos del usuario de la sesión. */
export const profileContext = writable<ProfileRequirements | null>(null);

/** Verifica si la sesión tiene al menos una membresía de clínica sin abrir la sesión ni redirigir. */
export async function verifyClinicMembership(
  session: SessionInput,
  clinic = "",
): Promise<boolean> {
  sessionTokens.save(session);
  try {
    const context = await userApi.getProfileRequirements();
    const inClinic = context.memberships.some(
      (membership) => !clinic || membership.organizationSubdomain === clinic,
    );
    if (!inClinic) {
      sessionTokens.clear();
      return false;
    }
    return true;
  } catch (error) {
    sessionTokens.clear();
    log.warn("No se pudo verificar las membresías de clínica", error);
    return false;
  }
}

/** Vuelve a leer del backend el rol, las membresías y los datos que faltan. */
export async function loadProfileContext(): Promise<ProfileRequirements | null> {
  if (!sessionTokens.get()) {
    profileContext.set(null);
    return null;
  }
  try {
    const context = await userApi.getProfileRequirements();
    profileContext.set(context);
    return context;
  } catch (error) {
    log.warn("No se pudo leer el contexto del perfil", error);
    return null;
  }
}

/** Membresía activa en una clínica activa con alguno de los roles. */
const activeIn =
  (...roles: MembershipRole[]) =>
  (membership: Membership) =>
    roles.includes(membership.role) &&
    membership.status === MembershipStatus.ACTIVE &&
    membership.organizationStatus === ClinicStatus.ACTIVE;

/** Aviso de una clínica restringida por falta de pago, o `null` si opera con normalidad. */
export function restrictionMessage(membership: Membership | undefined): string | null {
  switch (membership?.restriction) {
    case ServiceRestriction.READ_ONLY:
      return "Clínica en solo lectura: no se pueden crear ni reprogramar citas.";
    case ServiceRestriction.TERMINATED:
      return "El servicio de esta clínica está de baja por falta de pago.";
    default:
      return null;
  }
}

/** Puede buscar y ver pacientes: es médico o recepcionista activo en una clínica activa. */
export const canSearchPatients = derived(
  profileContext,
  ($context) =>
    $context?.memberships.some(
      activeIn(MembershipRole.PRACTITIONER, MembershipRole.RECEPTIONIST),
    ) ?? false,
);

/** Puede registrar pacientes sin cuenta: dueño, administrador o recepcionista activo. */
export const canRegisterPatients = derived(
  profileContext,
  ($context) =>
    $context?.memberships.some(
      activeIn(MembershipRole.OWNER, MembershipRole.ADMIN, MembershipRole.RECEPTIONIST),
    ) ?? false,
);

/** Clínicas activas donde atiende como médico activo («Mi agenda»). */
export const practitionerClinics = derived(profileContext, ($context) =>
  ($context?.memberships ?? []).filter(activeIn(MembershipRole.PRACTITIONER)),
);

/** Clínicas activas cuya agenda ve: como recepción o como médico (solo la suya). */
export const agendaClinics = derived(profileContext, ($context) => {
  const seen = new Set<string>();
  return ($context?.memberships ?? [])
    .filter(
      activeIn(
        MembershipRole.OWNER,
        MembershipRole.ADMIN,
        MembershipRole.RECEPTIONIST,
        MembershipRole.PRACTITIONER,
      ),
    )
    .filter((m) => !seen.has(m.organizationId) && seen.add(m.organizationId));
});

/** Ve «Mis clínicas»: tiene membresías o su cuenta es de personal (puede pedir entrar). */
export const showsClinics = derived(
  profileContext,
  ($context) =>
    ($context?.memberships.some(
      (membership) => membership.status !== MembershipStatus.SUSPENDED,
    ) ??
      false) ||
    ($context?.preferredRole ?? Role.PATIENT) !== Role.PATIENT,
);

/** Tiene alguna membresía (no suspendida) en una clínica. */
export const hasClinicMemberships = derived(
  profileContext,
  ($context) =>
    $context?.memberships.some(
      (membership) => membership.status !== MembershipStatus.SUSPENDED,
    ) ?? false,
);

export const preferredRole = derived(
  profileContext,
  ($context) => $context?.preferredRole ?? Role.PATIENT,
);

// Sin forma de renovar la sesión, se cierra y se vuelve al login.
onSessionExpired(() => {
  log.info("La sesión venció y no se pudo renovar");
  clearAuth();
});

if (browser && sessionTokens.get()) {
  void loadProfileContext();
}
