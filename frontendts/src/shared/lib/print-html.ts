/** Abre el diálogo de impresión con el documento, desde donde se guarda como PDF. */
export function printHtml(html: string): void {
  const frame = document.createElement("iframe");
  frame.style.display = "none";
  frame.onload = () => {
    frame.contentWindow?.addEventListener("afterprint", () => frame.remove());
    frame.contentWindow?.print();
  };
  frame.srcdoc = html;
  document.body.append(frame);
}
