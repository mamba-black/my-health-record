import {
  type CompleteProfileRequest,
  type SignInResponse,
  type SignUpRequest,
  type SignUpResponse,
  userApi,
} from "$shared/api";

export function signInWithGoogle(
  idToken: string,
  clinicSubdomain?: string,
): Promise<SignInResponse> {
  return userApi.signIn({ idToken, providerId: "google.com" }, clinicSubdomain);
}

export function completeProfile(
  request: CompleteProfileRequest,
): Promise<SignInResponse> {
  return userApi.completeProfile(request);
}

export function signUpAccount(
  request: SignUpRequest,
  clinicSubdomain?: string,
): Promise<SignUpResponse> {
  return userApi.signUp(request, clinicSubdomain);
}
