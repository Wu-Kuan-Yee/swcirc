// Minimal DOM construction helpers. Everything is built with DOM APIs (never
// innerHTML) so user-supplied content such as net names is always treated as
// text.

export type Child = Node | string;

export interface ElementProps {
  class?: string;
  text?: string;
  attrs?: Record<string, string | number | boolean | null | undefined>;
}

function applyProps(element: Element, props: ElementProps): void {
  if (props.class) element.setAttribute("class", props.class);
  if (props.attrs) {
    for (const [name, value] of Object.entries(props.attrs)) {
      if (value === undefined || value === null || value === false) continue;
      element.setAttribute(name, value === true ? "" : String(value));
    }
  }
  if (props.text !== undefined) element.textContent = props.text;
}

function appendChildren(element: Element, children: readonly Child[]): void {
  for (const child of children) {
    element.append(child);
  }
}

export function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: ElementProps = {},
  children: readonly Child[] = [],
): HTMLElementTagNameMap[K] {
  const element = document.createElement(tag);
  applyProps(element, props);
  appendChildren(element, children);
  return element;
}

export function svgEl<K extends keyof SVGElementTagNameMap>(
  tag: K,
  props: ElementProps = {},
  children: readonly Child[] = [],
): SVGElementTagNameMap[K] {
  const element = document.createElementNS("http://www.w3.org/2000/svg", tag);
  applyProps(element, props);
  appendChildren(element, children);
  return element;
}

export function clear(element: Element): void {
  while (element.firstChild) element.removeChild(element.firstChild);
}

export function replaceChildren(element: Element, children: readonly Child[]): void {
  clear(element);
  appendChildren(element, children);
}

export function setAttributes(
  element: Element,
  attrs: Record<string, string | number | boolean | null | undefined>,
): void {
  applyProps(element, { attrs });
}

/** Visually hidden node that is still announced by assistive technology. */
export function visuallyHidden(text: string): HTMLSpanElement {
  return el("span", { class: "visually-hidden", text });
}
