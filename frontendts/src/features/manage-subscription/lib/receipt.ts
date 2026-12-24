import { platformApi } from "$shared/api";

/** Abre la constancia del servidor en el diálogo de impresión, para guardarla como PDF. */
export async function printReceipt(organizationId: string, paymentId: string): Promise<void> {
  const { html } = await platformApi.getPaymentReceipt(organizationId, paymentId);
  const frame = document.createElement("iframe");
  frame.style.display = "none";
  frame.onload = () => {
    frame.contentWindow?.addEventListener("afterprint", () => frame.remove());
    frame.contentWindow?.print();
  };
  frame.srcdoc = html;
  document.body.append(frame);
}
