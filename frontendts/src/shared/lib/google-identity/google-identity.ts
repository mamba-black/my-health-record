import { GOOGLE_CLIENT_ID } from "$shared/config";
import { log } from "../logger";

export interface GoogleCredentialResponse {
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
  google?: { accounts?: { id?: GoogleAccountsId } };
};

const googleId = (): GoogleAccountsId | undefined =>
  (window as WindowWithGoogle).google?.accounts?.id;

/** Carga Google Identity Services si hace falta y dibuja su botón en `container`. */
export function mountGoogleButton(
  container: HTMLElement,
  onCredential: (response: GoogleCredentialResponse) => void,
  { onReady, onError }: { onReady?: () => void; onError?: () => void } = {},
) {
  const render = () => {
    const google = googleId();
    if (!google) return;
    google.initialize({
      client_id: GOOGLE_CLIENT_ID,
      callback: onCredential,
      use_fedcm_for_prompt: true,
      use_fedcm_for_button: true,
    });
    google.renderButton(container, {
      theme: "outline",
      size: "large",
      text: "continue_with",
      shape: "rectangular",
    });
    onReady?.();
  };

  if (googleId()) {
    render();
    return;
  }
  const script = document.createElement("script");
  script.src = "https://accounts.google.com/gsi/client";
  script.async = true;
  script.defer = true;
  script.onload = render;
  script.onerror = () => {
    log.error("Failed to load Google Identity Services script");
    onError?.();
  };
  document.head.appendChild(script);
}

/** Abre el selector de Google sin su botón. Devuelve `false` si aún no está disponible. */
export function promptGoogle(): boolean {
  const google = googleId();
  google?.prompt();
  return google !== undefined;
}
