import { GrpcWebFetchTransport } from "@protobuf-ts/grpcweb-transport";
import type { UnaryCall } from "@protobuf-ts/runtime-rpc";
import { grpcBaseUrl } from "../grpc/base-url";
import type {
  AdminClinic,
  AdminClinicDetail,
  ApproveProofRequest,
  AuditEventInfo,
  ChangePlanRequest,
  CreateOwnerClinicRequest,
  MarkMonthPaidRequest,
  MembershipRole,
  NetworkSubscriptionInfo,
  PaymentProofFile,
  PaymentProofs,
  PaymentReceipt,
  PlanSettingsInfo,
  RegisterPaymentRequest,
  SupportAgendaInfo,
} from "../grpc/generated/api";
import { PlatformAdminApiClient, PlatformAuthApiClient } from "../grpc/generated/api.client";
import { isUnauthenticated } from "../session";
import { toUserApiError } from "../user/user-api";
import { expireOperatorSession, openOperatorSession, operatorToken } from "./operator-session";

// Transporte propio, sin el interceptor de las clínicas: sus credenciales no se mezclan.
// El servidor solo atiende a operadores en los hosts de `PLATFORM_ALLOWED_HOSTS`.
const transport = new GrpcWebFetchTransport({
  baseUrl: import.meta.env.VITE_PLATFORM_API_URL ?? grpcBaseUrl,
  format: "binary",
});
const authClient = new PlatformAuthApiClient(transport);
const adminClient = new PlatformAdminApiClient(transport);

type Meta = { meta: { authorization: string } };

/** Llama con la sesión del operador. Si el servidor ya no la acepta, la cierra. */
async function call<T extends object>(
  run: (options: Meta) => UnaryCall<object, T>,
): Promise<T> {
  const token = operatorToken();
  try {
    return (await run({ meta: { authorization: `Bearer ${token ?? ""}` } })).response;
  } catch (error) {
    // Una respuesta tardía de una sesión anterior no cierra la actual.
    if (isUnauthenticated(error) && token === operatorToken()) expireOperatorSession();
    throw toUserApiError(error);
  }
}

/** Filas por página del listado y de la auditoría. */
export const ADMIN_PAGE_SIZE = 25;

export const platformApi = {
  /** Abre la sesión del operador. El código de seis dígitos sirve una sola vez. */
  async signIn(idToken: string, totpCode: string): Promise<void> {
    try {
      openOperatorSession((await authClient.signIn({ idToken, totpCode })).response);
    } catch (error) {
      throw toUserApiError(error);
    }
  },
  searchClinics: async (text: string, beforeId?: string): Promise<AdminClinic[]> =>
    (await call((options) => adminClient.searchClinics({ text, beforeId, limit: ADMIN_PAGE_SIZE }, options)))
      .clinics,
  getClinic: (organizationId: string): Promise<AdminClinicDetail> =>
    call((options) => adminClient.getClinic({ organizationId }, options)),
  requestSupportCode: (organizationId: string, reason: string) =>
    call((options) => adminClient.requestSupportCode({ organizationId, reason }, options)),
  confirmSupportCode: (organizationId: string, code: string): Promise<SupportAgendaInfo> =>
    call((options) => adminClient.confirmSupportCode({ organizationId, code }, options)),
  getSupportAgenda: (organizationId: string): Promise<SupportAgendaInfo> =>
    call((options) => adminClient.getSupportAgenda({ organizationId }, options)),
  createClinicForOwner: (request: CreateOwnerClinicRequest): Promise<AdminClinicDetail> =>
    call((options) => adminClient.createClinicForOwner(request, options)),
  suspendClinic: (organizationId: string, reason: string): Promise<AdminClinicDetail> =>
    call((options) => adminClient.suspendClinic({ organizationId, reason }, options)),
  reactivateClinic: (organizationId: string, reason: string): Promise<AdminClinicDetail> =>
    call((options) => adminClient.reactivateClinic({ organizationId, reason }, options)),
  /** Con `domain` vacío, quita el dominio propio. */
  setClinicDomain: (
    organizationId: string,
    domain: string,
    reason: string,
  ): Promise<AdminClinicDetail> =>
    call((options) => adminClient.setClinicDomain({ organizationId, domain, reason }, options)),
  renameClinic: (
    organizationId: string,
    name: string,
    subdomain: string,
    reason: string,
  ): Promise<AdminClinicDetail> =>
    call((options) => adminClient.renameClinic({ organizationId, name, subdomain, reason }, options)),
  blockMember: (organizationId: string, membershipId: string, reason: string): Promise<AdminClinicDetail> =>
    call((options) => adminClient.blockMember({ organizationId, membershipId, reason }, options)),
  unblockMember: (organizationId: string, membershipId: string, reason: string): Promise<AdminClinicDetail> =>
    call((options) => adminClient.unblockMember({ organizationId, membershipId, reason }, options)),
  inviteMember: (
    organizationId: string,
    email: string,
    role: MembershipRole,
    reason: string,
  ): Promise<AdminClinicDetail> =>
    call((options) => adminClient.inviteMember({ organizationId, email, role, reason }, options)),
  changeOwner: (organizationId: string, email: string, reason: string): Promise<AdminClinicDetail> =>
    call((options) => adminClient.changeOwner({ organizationId, email, reason }, options)),
  changePlan: (request: ChangePlanRequest): Promise<NetworkSubscriptionInfo> =>
    call((options) => adminClient.changePlan(request, options)),
  reviewPlanRequest: (networkId: string, rejectReason?: string): Promise<NetworkSubscriptionInfo> =>
    call((options) => adminClient.reviewPlanRequest({ networkId, rejectReason }, options)),
  setAccountBlocked: (
    organizationId: string,
    membershipId: string,
    blocked: boolean,
    reason: string,
  ): Promise<AdminClinicDetail> =>
    call((options) =>
      adminClient.setAccountBlocked({ organizationId, membershipId, blocked, reason }, options),
    ),
  registerPayment: (request: RegisterPaymentRequest): Promise<NetworkSubscriptionInfo> =>
    call((options) => adminClient.registerPayment(request, options)),
  markMonthPaid: (request: MarkMonthPaidRequest): Promise<NetworkSubscriptionInfo> =>
    call((options) => adminClient.markMonthPaid(request, options)),
  getPaymentReceipt: (organizationId: string, paymentId: string): Promise<PaymentReceipt> =>
    call((options) => adminClient.getPaymentReceipt({ organizationId, paymentId }, options)),
  getPlanSettings: async (): Promise<PlanSettingsInfo[]> =>
    (await call((options) => adminClient.getPlanSettings({}, options))).plans,
  updatePlanSettings: async (settings: PlanSettingsInfo, reason: string): Promise<PlanSettingsInfo[]> =>
    (await call((options) => adminClient.updatePlanSettings({ settings, reason }, options))).plans,
  listPaymentProofs: (organizationId: string): Promise<PaymentProofs> =>
    call((options) => adminClient.listPaymentProofs({ organizationId }, options)),
  getPaymentProofFile: (organizationId: string, proofId: string): Promise<PaymentProofFile> =>
    call((options) => adminClient.getPaymentProofFile({ organizationId, proofId }, options)),
  approvePaymentProof: (request: ApproveProofRequest): Promise<PaymentProofs> =>
    call((options) => adminClient.approvePaymentProof(request, options)),
  rejectPaymentProof: (organizationId: string, proofId: string, reason: string): Promise<PaymentProofs> =>
    call((options) => adminClient.rejectPaymentProof({ organizationId, proofId, reason }, options)),
  voidPayment: (paymentId: string, reason: string): Promise<NetworkSubscriptionInfo> =>
    call((options) => adminClient.voidPayment({ paymentId, reason }, options)),
  /** Historial de una red, del más reciente al más antiguo. */
  listNetworkEvents: async (networkId: string, beforeId?: string): Promise<AuditEventInfo[]> =>
    (await call((options) => adminClient.listAuditEvents({ networkId, beforeId, limit: ADMIN_PAGE_SIZE }, options)))
      .events,
};
