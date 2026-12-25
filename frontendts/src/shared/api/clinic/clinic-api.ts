import { clinicApiClient, clinicSubscriptionApiClient, supportAccessApiClient } from "../grpc";
import type {
  ClinicMember,
  ClinicExport,
  Invitation,
  IssuedInvitation,
  ClinicSummary,
  Membership,
  MembershipRole,
  NetworkSubscriptionInfo,
  PaymentReceipt,
  PaymentProofs,
  SubscriptionPlan,
  SupportAccess,
  UpdateClinicSetupRequest,
} from "../grpc/generated/api";
import { withSession } from "../session";
import { toUserApiError } from "../user/user-api";

const call = async <T>(run: () => PromiseLike<{ response: T }>): Promise<T> => {
  try {
    const { response } = await withSession(run);
    return response;
  } catch (error) {
    throw toUserApiError(error);
  }
};

/** Operaciones de clínica y membresía. Todas exigen sesión. */
export const clinicApi = {
  /** Otra clínica en la red de quien ya es dueño; el servidor completa sus datos. */
  createClinic: (name: string, subdomain: string) =>
    call(() =>
      clinicApiClient.createClinic({ ownerUserId: "", name, subdomain, givenName: "" }),
    ),
  createIndependentClinic: (name: string, subdomain: string) =>
    call(() => clinicApiClient.createIndependentClinic({ name, subdomain })),
  listIndependentClinics: () => call(() => clinicApiClient.listIndependentClinics({})),
  /** Soporte temporal de la clínica; solo para su dueño. */
  getSupportAccess: (organizationId: string): Promise<SupportAccess> =>
    call(() => supportAccessApiClient.getSupportAccess({ organizationId })),
  grantSupportAccess: (organizationId: string, hours: number, reason: string): Promise<SupportAccess> =>
    call(() => supportAccessApiClient.grantSupportAccess({ organizationId, hours, reason })),
  revokeSupportAccess: (organizationId: string): Promise<SupportAccess> =>
    call(() => supportAccessApiClient.revokeSupportAccess({ organizationId })),
  /** Comprobantes de pago de la clínica; solo para su dueño. */
  listPaymentProofs: (organizationId: string): Promise<PaymentProofs> =>
    call(() => clinicSubscriptionApiClient.listMyPaymentProofs({ organizationId })),
  uploadPaymentProof: (organizationId: string, fileName: string, content: Uint8Array): Promise<PaymentProofs> =>
    call(() => clinicSubscriptionApiClient.uploadPaymentProof({ organizationId, fileName, content })),
  getMySubscription: (organizationId: string): Promise<NetworkSubscriptionInfo> =>
    call(() => clinicSubscriptionApiClient.getMySubscription({ organizationId })),
  requestPlanChange: (
    organizationId: string,
    plan: SubscriptionPlan,
    contractedPractitioners: number,
  ): Promise<NetworkSubscriptionInfo> =>
    call(() =>
      clinicSubscriptionApiClient.requestPlanChange({ organizationId, plan, contractedPractitioners }),
    ),
  getMyPaymentReceipt: (organizationId: string, paymentId: string): Promise<PaymentReceipt> =>
    call(() => clinicSubscriptionApiClient.getMyPaymentReceipt({ organizationId, paymentId })),
  exportClinic: (organizationId: string): Promise<ClinicExport> =>
    call(() => clinicApiClient.exportClinic({ organizationId })),
  joinClinic: (membershipId: string): Promise<Membership> =>
    call(() => clinicApiClient.joinClinic({ membershipId })),
  activatePractitioner: (membershipId: string): Promise<Membership> =>
    call(() => clinicApiClient.activatePractitioner({ membershipId })),
  activateClinic: (organizationId: string): Promise<ClinicSummary> =>
    call(() => clinicApiClient.activateClinic({ organizationId })),
  updateClinicSetup: (request: UpdateClinicSetupRequest): Promise<ClinicSummary> =>
    call(() => clinicApiClient.updateClinicSetup(request)),
  /** Pide entrar a una clínica existente (por su enlace) como médico o recepcionista. */
  requestMembership: (subdomain: string, role: MembershipRole): Promise<Membership> =>
    call(() => clinicApiClient.requestMembership({ subdomain, role })),
  approveMembership: (membershipId: string): Promise<Membership> =>
    call(() => clinicApiClient.approveMembership({ membershipId })),
  /** Suspende una membresía; sobre una solicitud, la rechaza. */
  suspendMembership: (membershipId: string): Promise<Membership> =>
    call(() => clinicApiClient.suspendMembership({ membershipId })),
  issueInvitation: (organizationId: string, role: MembershipRole): Promise<IssuedInvitation> =>
    call(() => clinicApiClient.issueInvitation({ organizationId, role })),
  listInvitations: async (organizationId: string): Promise<Invitation[]> =>
    (await call(() => clinicApiClient.listInvitations({ organizationId }))).invitations,
  revokeInvitation: async (organizationId: string, invitationId: string): Promise<Invitation[]> =>
    (await call(() => clinicApiClient.revokeInvitation({ organizationId, invitationId }))).invitations,
  redeemInvitation: (code: string): Promise<Membership> =>
    call(() => clinicApiClient.redeemInvitation({ code })),
  inviteMember: (organizationId: string, email: string, role: MembershipRole): Promise<Membership> =>
    call(() => clinicApiClient.inviteMember({ organizationId, email, role })),
  listClinicMembers: async (organizationId: string): Promise<ClinicMember[]> =>
    (await call(() => clinicApiClient.listClinicMembers({ organizationId }))).members,
};
