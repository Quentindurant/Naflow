// Runtime JSX de @naflow/ui (`"jsxImportSource": "@naflow/ui"`) : `<Col gap={16}>…</Col>`
// appelle le composant une fois, avec ses propriétés et ses enfants.

import { untrack, type Child } from "./index";

type Component<P> = (props: P) => Child;

export function jsx<P>(type: Component<P> | string, props: P): Child {
  if (typeof type === "function") return untrack(() => type(props ?? ({} as P)));
  throw new Error(
    `<${type}> : une app Naflow est native, sans balises HTML. Utilise <Col>, <Row>, <Text>, <Button>… de @naflow/ui.`,
  );
}

export const jsxs = jsx;
export const jsxDEV = jsx;

export function Fragment(props: { children?: Child }): Child {
  return props.children ?? null;
}

export declare namespace JSX {
  type Element = Child;
  // Pas d'éléments intrinsèques (pas de <div>) : seulement des composants.
  // eslint-disable-next-line @typescript-eslint/no-empty-interface
  interface IntrinsicElements {}
  interface ElementChildrenAttribute {
    children: unknown;
  }
}
