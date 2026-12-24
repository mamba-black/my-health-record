import { formatDay, formatSoles, PAYMENT_METHOD_LABELS, todayInLima } from "$entities/subscription";
import type { AdminClinic, PaymentInfo } from "$shared/api";

const escapeHtml = (text: string): string =>
  text.replace(/[&<>"']/g, (character) => `&#${character.charCodeAt(0)};`);

/** Constancia interna del pago. No reemplaza a una boleta ni a una factura. */
function receiptHtml(clinic: AdminClinic, payment: PaymentInfo): string {
  const rows = [
    ["Constancia N.º", payment.id],
    ["Clínica", clinic.legalName ?? clinic.name],
    ["RUC", clinic.taxId ?? "—"],
    ["Monto", formatSoles(payment.amountCents)],
    ["Medio de pago", PAYMENT_METHOD_LABELS[payment.method]],
    ["Referencia", payment.reference],
    ["Fecha de pago", formatDay(payment.paidOn)],
    ["Periodo cubierto", `${formatDay(payment.periodStart)} – ${formatDay(payment.periodEnd)}`],
    ["Emitida", formatDay(todayInLima())],
  ];
  const cells = rows
    .map(([label, value]) => `<tr><th>${label}</th><td>${escapeHtml(value)}</td></tr>`)
    .join("");
  return `<!doctype html><html lang="es"><head><meta charset="utf-8">
<title>Constancia de pago ${escapeHtml(payment.reference)}</title>
<style>body{font-family:sans-serif;margin:48px;color:#0f172a}table{border-collapse:collapse;width:100%}
th,td{border-bottom:1px solid #cbd5e1;padding:8px;text-align:left}th{width:35%}p{color:#475569}</style></head>
<body><h1>ClickCare</h1><h2>Constancia de pago</h2><table>${cells}</table>
<p>Documento informativo. No es un comprobante de pago ante SUNAT.</p></body></html>`;
}

/** Abre el diálogo de impresión, desde donde se guarda como PDF. */
export function printReceipt(clinic: AdminClinic, payment: PaymentInfo): void {
  const frame = document.createElement("iframe");
  frame.style.display = "none";
  frame.onload = () => {
    frame.contentWindow?.addEventListener("afterprint", () => frame.remove());
    frame.contentWindow?.print();
  };
  frame.srcdoc = receiptHtml(clinic, payment);
  document.body.append(frame);
}
