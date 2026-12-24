import { platformApi } from "$shared/api";
import { printHtml } from "$shared/lib";

export async function printReceipt(organizationId: string, paymentId: string): Promise<void> {
  printHtml((await platformApi.getPaymentReceipt(organizationId, paymentId)).html);
}
