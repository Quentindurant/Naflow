// @naflow/ui : écrire une app Naflow en TypeScript/JSX. L'interface est rendue par le noyau
// Rust (pas de WebView, pas de DOM) ; ce paquet gère la réactivité et décrit l'interface.
// Documentation : docs/guide/typescript.md · Conception : ADR 0012, RFC 0004.
//
// Modèle (comme SolidJS) : un composant s'exécute UNE fois. Ce qui doit changer à l'écran
// s'écrit sous forme de fonction ou de signal : `<Text>{() => `Total : ${total.get()}`}</Text>`.

// `console.log` est disponible dans l'app : ses messages arrivent dans les journaux de
// l'appareil (préfixe « [js] »). Déclaré ici : le TypeScript d'une app n'a pas les types du DOM.
declare global {
  // eslint-disable-next-line no-var
  var console: {
    log(...args: unknown[]): void;
    info(...args: unknown[]): void;
    warn(...args: unknown[]): void;
    error(...args: unknown[]): void;
  };
  // `fetch`, `Headers` et `Response` globaux (RFC 0007), installés plus bas : le code
  // existant qui les appelle sans import se vérifie avec `tsc` (B-106f).
  // eslint-disable-next-line no-var
  var fetch: typeof naflowFetch;
  // eslint-disable-next-line no-var
  var Headers: typeof NaflowHeaders;
  // eslint-disable-next-line no-var
  var Response: typeof NaflowResponse;
  type Headers = NaflowHeaders;
  type Response = NaflowResponse;
  type RequestInit = NaflowRequestInit;
}

// ---------------------------------------------------------------------------------------
// Réactivité
// ---------------------------------------------------------------------------------------

type Cleanup = () => void;

interface Owner {
  cleanups: Cleanup[];
  owned: Computation[];
}

interface Computation extends Owner {
  fn: () => void;
  sources: Set<Source>;
  dirty: boolean;
  disposed: boolean;
}

interface Source {
  observers: Set<Computation>;
}

let owner: Owner | null = null;
let observer: Computation | null = null;
let batchDepth = 0;
let flushing = false;
const queue: Computation[] = [];

/** Une valeur observable : lire avec `get()` (dans une fonction réactive), écrire avec `set()`. */
export interface Signal<T> {
  get(): T;
  /** Lit sans s'abonner. */
  peek(): T;
  set(value: T): void;
  update(f: (value: T) => T): void;
}

/** Crée un signal. */
export function signal<T>(initial: T): Signal<T> {
  let value = initial;
  const source: Source = { observers: new Set() };
  const s: Signal<T> = {
    get() {
      if (observer) {
        source.observers.add(observer);
        observer.sources.add(source);
      }
      return value;
    },
    peek: () => value,
    set(next: T) {
      if (Object.is(next, value)) return;
      value = next;
      for (const c of [...source.observers]) schedule(c);
      flush();
    },
    update(f) {
      s.set(f(value));
    },
  };
  return s;
}

function schedule(c: Computation) {
  if (!c.dirty && !c.disposed) {
    c.dirty = true;
    queue.push(c);
  }
}

function flush() {
  if (batchDepth > 0 || flushing) return;
  flushing = true;
  try {
    while (queue.length > 0) {
      const c = queue.shift()!;
      if (c.dirty && !c.disposed) run(c);
    }
  } finally {
    flushing = false;
  }
}

function cleanup(o: Owner) {
  for (const c of o.owned.splice(0)) dispose(c);
  for (const f of o.cleanups.splice(0)) f();
}

function dispose(c: Computation) {
  c.disposed = true;
  for (const s of c.sources) s.observers.delete(c);
  c.sources.clear();
  cleanup(c);
}

function run(c: Computation) {
  c.dirty = false;
  cleanup(c);
  for (const s of c.sources) s.observers.delete(c);
  c.sources.clear();
  const prevOwner = owner;
  const prevObserver = observer;
  owner = c;
  observer = c;
  try {
    c.fn();
  } finally {
    owner = prevOwner;
    observer = prevObserver;
  }
}

/** Exécute `fn` maintenant, puis chaque fois qu'un signal qu'elle lit change. */
export function effect(fn: () => void): void {
  const c: Computation = { fn, sources: new Set(), dirty: false, disposed: false, cleanups: [], owned: [] };
  if (owner) owner.owned.push(c);
  run(c);
}

/** Valeur dérivée, recalculée seulement quand ses dépendances changent. */
export function memo<T>(fn: () => T): () => T {
  const s = signal<T>(undefined as T);
  effect(() => s.set(fn()));
  return () => s.get();
}

/** Regroupe plusieurs écritures : les effets ne s'exécutent qu'une fois, à la fin. */
export function batch<T>(fn: () => T): T {
  batchDepth++;
  try {
    return fn();
  } finally {
    batchDepth--;
    flush();
  }
}

/** Lit des signaux sans s'y abonner. */
export function untrack<T>(fn: () => T): T {
  const prev = observer;
  observer = null;
  try {
    return fn();
  } finally {
    observer = prev;
  }
}

/** Code à exécuter quand la portée courante est détruite (contenu remplacé, écran quitté). */
export function onCleanup(fn: Cleanup): void {
  if (owner) owner.cleanups.push(fn);
}

function root<T>(fn: (dispose: Cleanup) => T): T {
  const o: Owner = { cleanups: [], owned: [] };
  const prevOwner = owner;
  const prevObserver = observer;
  owner = o;
  observer = null;
  try {
    return fn(() => cleanup(o));
  } finally {
    owner = prevOwner;
    observer = prevObserver;
  }
}

// ---------------------------------------------------------------------------------------
// Description de l'interface
// ---------------------------------------------------------------------------------------

/** Un élément d'interface (produit par les composants). */
export interface Desc {
  readonly $naflow: true;
  readonly k: string;
  readonly p: Record<string, unknown>;
}

/** Ce qu'un composant peut contenir : éléments, texte, nombres, fonctions réactives, listes. */
export type Child = Desc | string | number | boolean | null | undefined | Signal<unknown> | (() => Child) | Child[];

/** Valeur fixe, fonction réactive ou signal. */
export type Reactive<T> = T | (() => T) | Signal<T>;

function desc(k: string, p: object): Desc {
  return { $naflow: true, k, p: p as Record<string, unknown> };
}

function isDesc(v: unknown): v is Desc {
  return typeof v === "object" && v !== null && (v as Desc).$naflow === true;
}

function isSignal(v: unknown): v is Signal<unknown> {
  return typeof v === "object" && v !== null && typeof (v as Signal<unknown>).get === "function" && "set" in v;
}

// Ce que le noyau offre au JavaScript (voir crates/naflow-js/src/engine.rs).
declare const __naflow: {
  cell(json: string): number;
  set(id: number, json: string): void;
  slot(json: string): number;
  fill(id: number, json: string): void;
  input(initial: string, onChange: number): number;
  setInput(id: number, text: string): void;
  free(json: string): void;
  log(level: number, message: string): void;
  navigate(kind: string, path: string): void;
  native(name: string, argJson: string): string;
  nativeAsync(name: string, argJson: string, callback: number): void;
};

type HostNode =
  | null
  | string
  | { k: string; p: Record<string, unknown>; c?: HostNode[] }
  | { $slot: number }
  | { $children: true };

const callbacks = new Map<number, (arg?: string) => void>();
let nextCallback = 0;

function callback(fn: (arg?: string) => void): { $cb: number } {
  const id = ++nextCallback;
  callbacks.set(id, fn);
  onCleanup(() => callbacks.delete(id));
  return { $cb: id };
}

(globalThis as Record<string, unknown>).__naflow_dispatch = (id: number, arg?: string) => {
  batch(() => callbacks.get(id)?.(arg));
};

/** Une cellule du noyau qui suit `fn` : seul le nœud qui l'utilise est mis à jour. */
function cell(fn: () => unknown): { $cell: number } {
  const id = __naflow.cell("null");
  effect(() => __naflow.set(id, JSON.stringify(fn() ?? null)));
  onCleanup(() => __naflow.free(JSON.stringify([id])));
  return { $cell: id };
}

function flatten(children: Child, out: Child[] = []): Child[] {
  if (Array.isArray(children)) for (const c of children) flatten(c, out);
  else if (children !== null && children !== undefined && typeof children !== "boolean") out.push(children);
  return out;
}

function resolve(child: Child): Child {
  let c = child;
  while (typeof c === "function" || isSignal(c)) c = typeof c === "function" ? c() : (c.get() as Child);
  return c;
}

function compileList(children: Child, direction: string): HostNode[] {
  return flatten(children).map((c) => compileChild(c, direction));
}

function compileChild(child: Child, direction: string): HostNode {
  if (typeof child === "function" || isSignal(child)) return slot(() => resolve(child), direction);
  if (typeof child === "string" || typeof child === "number") return String(child);
  if (isDesc(child)) return compileDesc(child);
  if (Array.isArray(child)) return { k: direction, p: {}, c: compileList(child, direction) };
  return null;
}

function slot(fn: () => Child, direction: string): { $slot: number } {
  const id = __naflow.slot("null");
  let disposeInner: Cleanup | null = null;
  // Un contenu reconstruit plus tard voit les paramètres de l'écran où il a été créé.
  const params = currentParams;
  effect(() => {
    const value = fn();
    untrack(() => {
      disposeInner?.();
      const node = withParams(params, () =>
        root((dispose) => {
          disposeInner = dispose;
          return compileChild(value, direction);
        }),
      );
      __naflow.fill(id, JSON.stringify(node));
    });
  });
  onCleanup(() => {
    disposeInner?.();
    __naflow.free(JSON.stringify([id]));
  });
  return { $slot: id };
}

const TEXTUAL = new Set(["text", "button", "button_tonal"]);

function compileDesc(d: Desc): HostNode {
  if (d.k === "input") return compileInput(d);
  if (d.k === "router") return compileRouter(d.p as unknown as RouterProps);
  if (d.k === "$children") return { $children: true };
  const p: Record<string, unknown> = {};
  for (const [key, v] of Object.entries(d.p)) {
    if (key === "children" || key === "variant" || v === undefined) continue;
    if (key.startsWith("on") && typeof v === "function") p[key] = callback(v as (arg?: string) => void);
    else if (typeof v === "function") p[key] = cell(v as () => unknown);
    else if (isSignal(v)) p[key] = cell(() => v.get());
    else p[key] = v;
  }
  const children = d.p.children as Child;
  if (TEXTUAL.has(d.k)) {
    const parts = flatten(children);
    const dynamic = parts.some((c) => typeof c === "function" || isSignal(c));
    const join = () => parts.map((c) => String(resolve(c) ?? "")).join("");
    p.content = dynamic ? cell(join) : join();
    return { k: d.k, p };
  }
  return { k: d.k, p, c: compileList(children, d.k === "row" ? "row" : "col") };
}

function compileInput(d: Desc): HostNode {
  const value = d.p.value as Signal<string>;
  const { $cb } = callback((text) => value.set(text ?? ""));
  const id = __naflow.input(value.peek(), $cb);
  effect(() => __naflow.setInput(id, value.get()));
  onCleanup(() => __naflow.free(JSON.stringify([id])));
  const p: Record<string, unknown> = { $input: id };
  for (const key of ["placeholder", "label", "width", "grow", "fillWidth"]) if (d.p[key] !== undefined) p[key] = d.p[key];
  if (typeof d.p.onSubmit === "function") p.onSubmit = callback(d.p.onSubmit as () => void);
  return { k: "input", p };
}

// ---------------------------------------------------------------------------------------
// Routeur (RFC 0006) : plusieurs écrans, routes à la Next.js
// ---------------------------------------------------------------------------------------

/** Paramètres d'une route : `[id]` → une chaîne, `[...slug]` → un tableau. */
export type Params = Record<string, string | string[]>;

/** Ce que reçoit un écran : `export default function Page({ params })`, comme Next.js. */
export interface PageProps<P extends Params = Params> {
  params: P;
}

/** Ce que reçoit un layout : ses paramètres et `children`, l'écran courant à placer. */
export interface LayoutProps<P extends Params = Params> {
  params: P;
  children: Child;
}

export interface RouterProps {
  /** Les écrans : `{ path: "/produits/[id]", page: Produit }`. */
  pages: { path: string; page: (props: PageProps) => Child }[];
  /** Les layouts : `{ path: "/", layout: Cadre }` enveloppe toute l'app. */
  layouts?: { path: string; layout: (props: LayoutProps) => Child }[];
  /** L'écran d'une adresse inconnue. */
  notFound?: (props: { pathname: string }) => Child;
  /** Le premier écran (par défaut `/`). */
  initial?: string;
}

const screens = new Map<number, (raw: Record<string, string[]>) => Child>();
let nextScreen = 0;
let currentParams: Params = {};

function withParams<T>(params: Params, fn: () => T): T {
  const prev = currentParams;
  currentParams = params;
  try {
    return fn();
  } finally {
    currentParams = prev;
  }
}

/** `/docs/[...slug]` → `{ slug }` : les paramètres qui sont des listes. */
function catchAlls(path: string): Set<string> {
  return new Set([...path.matchAll(/\[\[?\.\.\.([^\]]+)\]\]?/g)].map((m) => m[1]));
}

function toParams(raw: Record<string, string[]>, lists: Set<string>): Params {
  const out: Params = {};
  for (const [name, values] of Object.entries(raw)) out[name] = lists.has(name) ? values : (values[0] ?? "");
  return out;
}

function registerScreen(build: (raw: Record<string, string[]>) => Child): number {
  const id = ++nextScreen;
  screens.set(id, build);
  onCleanup(() => screens.delete(id));
  return id;
}

const CHILDREN: Desc = desc("$children", {});

function compileRouter(p: RouterProps): HostNode {
  const pages = p.pages.map((r) => {
    const lists = catchAlls(r.path);
    return {
      path: r.path,
      id: registerScreen((raw) => {
        const params = toParams(raw, lists);
        return withParams(params, () => r.page({ params }));
      }),
    };
  });
  const layouts = (p.layouts ?? []).map((l) => {
    const lists = catchAlls(l.path);
    return {
      path: l.path,
      id: registerScreen((raw) => {
        const params = toParams(raw, lists);
        return withParams(params, () => l.layout({ params, children: CHILDREN }));
      }),
    };
  });
  const notFound = p.notFound;
  return {
    k: "router",
    p: {
      pages,
      layouts,
      notFound: notFound ? registerScreen((raw) => notFound({ pathname: raw.pathname?.[0] ?? "" })) : undefined,
      initial: p.initial,
    },
  };
}

// Le noyau demande un écran quand il l'ouvre, et le libère quand il le ferme.
(globalThis as Record<string, unknown>).__naflow_screen = (id: number, rawJson: string) => {
  const build = screens.get(id);
  const raw = JSON.parse(rawJson) as Record<string, string[]>;
  return root((dispose) => {
    const done = ++nextCallback;
    callbacks.set(done, () => {
      callbacks.delete(done);
      dispose();
    });
    const node = build ? compileChild(untrack(() => build(raw)), "col") : null;
    return JSON.stringify({ dispose: done, node });
  });
};

const location = signal("");
(globalThis as Record<string, unknown>).__naflow_location = (path: string) => location.set(path);

/**
 * Plusieurs écrans, avec les routes de Next.js (`/produits/[id]`, `[...slug]`, groupes) :
 *
 * ```tsx
 * <Router
 *   layouts={[{ path: "/", layout: Cadre }]}
 *   pages={[{ path: "/", page: Accueil }, { path: "/produits/[id]", page: Produit }]}
 * />
 * ```
 *
 * La pile d'écrans, le bouton retour et les transitions sont en Rust. L'écran du dessous
 * reste construit : au retour, il est retrouvé tel quel.
 */
export const Router = (p: RouterProps): Desc => desc("router", p);

/** Navigation, comme `useRouter()` de Next.js. */
export const router = {
  /** Ouvre l'écran par-dessus le courant. */
  push: (href: string): void => __naflow.navigate("push", href),
  /** Remplace l'écran courant. */
  replace: (href: string): void => __naflow.navigate("replace", href),
  /** Ferme l'écran courant, comme le bouton retour. */
  back: (): void => __naflow.navigate("back", ""),
  /** Ferme tout et ouvre cet écran (après une connexion…). */
  reset: (href: string): void => __naflow.navigate("reset", href),
};

/** Comme `useRouter()` de `next/navigation`. */
export function useRouter(): typeof router {
  return router;
}

/** Les paramètres de l'écran courant, comme `useParams()` de Next.js (dans un composant). */
export function useParams<P extends Params = Params>(): P {
  return currentParams as P;
}

/** L'adresse affichée (`/produits/42`). Réactive : `{() => pathname()}` suit la navigation. */
export function pathname(): string {
  return location.get();
}

/** Comme `usePathname()` de Next.js : l'adresse affichée (réactive, comme `pathname`). */
export const usePathname = pathname;

/**
 * Un lien vers un écran, comme `<Link>` de `next/link` : `<Link href="/produits/42">Voir</Link>`.
 * Avec du texte seul, c'est un texte cliquable (styles de texte acceptés) ; sinon un bloc.
 */
export function Link(p: BoxProps & TextStyleProps & { href: string; replace?: boolean; children?: Child }): Desc {
  const { href, replace, ...rest } = p;
  const go = () => {
    p.onClick?.();
    if (replace) router.replace(href);
    else router.push(href);
  };
  const parts = flatten(p.children);
  const textual = parts.every((c) => typeof c === "string" || typeof c === "number" || typeof c === "function");
  return desc(textual ? "text" : "col", { ...rest, onClick: go });
}

/** Démarre l'app : `mount(App)` (le bundle produit par `naflow` l'appelle pour toi). */
export function mount(App: (props: Record<string, never>) => Child): void {
  (globalThis as Record<string, unknown>).__naflow_main = () =>
    root(() => JSON.stringify(compileChild(untrack(() => App({})), "col")));
}

// ---------------------------------------------------------------------------------------
// Composants
// ---------------------------------------------------------------------------------------

/** Mise en page et apparence, communes à tous les éléments (unités : px logiques). */
export interface BoxProps {
  gap?: Reactive<number>;
  padding?: Reactive<number>;
  paddingX?: Reactive<number>;
  paddingY?: Reactive<number>;
  paddingTop?: Reactive<number>;
  paddingBottom?: Reactive<number>;
  paddingLeft?: Reactive<number>;
  paddingRight?: Reactive<number>;
  margin?: Reactive<number>;
  marginX?: Reactive<number>;
  marginY?: Reactive<number>;
  marginTop?: Reactive<number>;
  marginBottom?: Reactive<number>;
  width?: Reactive<number>;
  height?: Reactive<number>;
  minWidth?: Reactive<number>;
  minHeight?: Reactive<number>;
  maxWidth?: Reactive<number>;
  maxHeight?: Reactive<number>;
  /** Part de l'espace libre (flex-grow). */
  grow?: Reactive<number>;
  /** Remplit le parent. */
  fill?: boolean;
  fillWidth?: boolean;
  /** Centre les enfants dans les deux axes. */
  center?: boolean;
  alignStart?: boolean;
  alignCenter?: boolean;
  alignEnd?: boolean;
  justifyCenter?: boolean;
  justifyBetween?: boolean;
  justifyEnd?: boolean;
  wrap?: boolean;
  clip?: boolean;
  hidden?: Reactive<boolean>;
  /** Désactive l'élément (comme `disabled` en HTML) : appuis ignorés, rendu estompé. */
  disabled?: Reactive<boolean>;
  /** Couleur de fond : `#RRGGBB`, `#RRGGBBAA`, `white`… */
  bg?: Reactive<string>;
  radius?: Reactive<number>;
  opacity?: Reactive<number>;
  /** Ombre portée (0 à 5). */
  elevation?: Reactive<number>;
  /** Nom pour les tests et l'accessibilité. */
  label?: string;
  onClick?: () => void;
  children?: Child;
}

/** Style du texte (aussi valable sur un conteneur : hérité par ses textes). */
export interface TextStyleProps {
  /** Taille de police. */
  size?: Reactive<number>;
  color?: Reactive<string>;
  bold?: boolean;
  semibold?: boolean;
  medium?: boolean;
  textCenter?: boolean;
}

export type ContainerProps = BoxProps & TextStyleProps;

/** Colonne : enfants l'un sous l'autre. */
export const Col = (p: ContainerProps): Desc => desc("col", p);
/** Ligne : enfants côte à côte. */
export const Row = (p: ContainerProps): Desc => desc("row", p);
/** Superposition : enfants les uns sur les autres. */
export const Stack = (p: ContainerProps): Desc => desc("stack", p);
/** Carte : fond, coins arrondis, ombre. */
export const Card = (p: ContainerProps): Desc => desc("card", p);
/** Zone qui défile (verticalement), avec inertie et rebond. */
export const Scroll = (p: ContainerProps): Desc => desc("scroll", p);
/** Espace extensible. */
export const Spacer = (p: BoxProps = {}): Desc => desc("spacer", p);
/** Trait de séparation. */
export const Divider = (p: BoxProps = {}): Desc => desc("divider", p);

/** Texte. Ses enfants peuvent être des fonctions ou des signaux : il se met à jour seul. */
export const Text = (p: BoxProps & TextStyleProps): Desc => desc("text", p);

/** Bouton. `variant="tonal"` pour un bouton secondaire. */
export const Button = (p: BoxProps & TextStyleProps & { variant?: "plein" | "tonal" }): Desc =>
  desc(p.variant === "tonal" ? "button_tonal" : "button", p);

/** Champ de saisie lié à un signal. */
export const TextInput = (p: {
  value: Signal<string>;
  placeholder?: string;
  label?: string;
  width?: number;
  grow?: number;
  fillWidth?: boolean;
  onSubmit?: () => void;
}): Desc => desc("input", p);

/** Affiche `children` quand `when()` est vrai, sinon `fallback`. */
export function Show(p: { when: () => unknown; fallback?: Child; children?: Child }): Child {
  return () => (p.when() ? p.children : (p.fallback ?? null));
}

/** Une entrée par élément de `each()` ; la liste se met à jour quand le tableau change. */
export function For<T>(p: { each: () => readonly T[]; children: (item: T, index: number) => Child }): Child {
  return () => p.each().map((item, i) => p.children(item, i));
}

// ---------------------------------------------------------------------------------------
// Modules natifs (l'équivalent des paquets expo-*), servis par naflow-modules (Rust).
// Appels synchrones ; une erreur (fonctionnalité absente, nom inconnu) lève une exception.
// ---------------------------------------------------------------------------------------

type Reply<T> = { ok?: T; error?: string };

function unwrap<T>(reply: Reply<T>): T {
  if (reply.error !== undefined) throw new Error(reply.error);
  return reply.ok as T;
}

function native<T>(name: string, arg: unknown = null): T {
  return unwrap(JSON.parse(__naflow.native(name, JSON.stringify(arg))) as Reply<T>);
}

/** Appel natif asynchrone : la promesse est tenue quand le système répond. */
function nativeAsync<T>(name: string, arg: unknown = null): Promise<T> {
  return new Promise<T>((resolve, reject) => {
    // Rappel à usage unique, indépendant de la portée réactive (il peut répondre après
    // le démontage du composant qui l'a demandé).
    const id = ++nextCallback;
    callbacks.set(id, (json) => {
      callbacks.delete(id);
      try {
        resolve(unwrap(JSON.parse(json ?? "{}") as Reply<T>));
      } catch (e) {
        reject(e);
      }
    });
    __naflow.nativeAsync(name, JSON.stringify(arg), id);
  });
}

// ---------------------------------------------------------------------------------------
// Réseau : fetch (RFC 0007)
// ---------------------------------------------------------------------------------------

/** En-têtes d'une requête ou d'une réponse (noms sans casse), comme `Headers` du web. */
export class Headers {
  private readonly list: [string, string][] = [];

  constructor(init?: Headers | Record<string, string> | [string, string][]) {
    if (init instanceof Headers) init.forEach((v, n) => this.append(n, v));
    else if (Array.isArray(init)) for (const [n, v] of init) this.append(n, v);
    else if (init) for (const n of Object.keys(init)) this.append(n, init[n]);
  }

  append(name: string, value: string): void {
    this.list.push([String(name).toLowerCase(), String(value)]);
  }

  set(name: string, value: string): void {
    this.delete(name);
    this.append(name, value);
  }

  delete(name: string): void {
    const n = name.toLowerCase();
    for (let i = this.list.length - 1; i >= 0; i--) if (this.list[i][0] === n) this.list.splice(i, 1);
  }

  get(name: string): string | null {
    const n = name.toLowerCase();
    const found = this.list.filter(([k]) => k === n).map(([, v]) => v);
    return found.length > 0 ? found.join(", ") : null;
  }

  has(name: string): boolean {
    return this.get(name) !== null;
  }

  forEach(fn: (value: string, name: string) => void): void {
    for (const [n, v] of this.list) fn(v, n);
  }

  /** Les paires `[nom, valeur]`, noms en minuscules. */
  entries(): [string, string][] {
    return this.list.map(([n, v]) => [n, v]);
  }
}

/** Réponse de `fetch` : `ok`, `status`, `headers`, `text()`, `json()`. */
export class Response {
  readonly status: number;
  readonly ok: boolean;
  readonly statusText = "";
  readonly url: string;
  readonly headers: Headers;
  private readonly body: string;
  private used = false;

  constructor(body: string, init: { status: number; url?: string; headers?: [string, string][] }) {
    this.body = body;
    this.status = init.status;
    this.ok = init.status >= 200 && init.status < 300;
    this.url = init.url ?? "";
    this.headers = new Headers(init.headers ?? []);
  }

  get bodyUsed(): boolean {
    return this.used;
  }

  private read(): string {
    if (this.used) throw new TypeError("fetch : le corps de la réponse a déjà été lu");
    this.used = true;
    return this.body;
  }

  text(): Promise<string> {
    try {
      return Promise.resolve(this.read());
    } catch (e) {
      return Promise.reject(e);
    }
  }

  json<T = unknown>(): Promise<T> {
    return this.text().then((t) => JSON.parse(t) as T);
  }
}

/** Options de `fetch` (sous-ensemble du standard : le corps est du texte). */
export interface RequestInit {
  method?: string;
  headers?: Headers | Record<string, string> | [string, string][];
  body?: string | null;
}

/**
 * `fetch` du web, fait en Rust (RFC 0007) : HTTPS vers les hôtes déclarés dans
 * `naflow.toml` (`[modules] fetch = { hotes = [...] }`), `localhost` en développement.
 * Une requête refusée, un délai écoulé ou une erreur réseau rejettent la promesse
 * (`TypeError`, comme le standard) ; un 404 ou un 500 est une réponse (`ok === false`).
 *
 * ```ts
 * const r = await fetch("https://api.monsite.fr/produits");
 * const produits = await r.json();
 * ```
 */
export function fetch(input: string | { url: string } | { href: string }, init: RequestInit = {}): Promise<Response> {
  const url = typeof input === "string" ? input : "url" in input ? input.url : input.href;
  if (init.body !== undefined && init.body !== null && typeof init.body !== "string") {
    return Promise.reject(new TypeError("fetch : corps attendu en texte (JSON.stringify)"));
  }
  const request = {
    method: (init.method ?? "GET").toUpperCase(),
    url,
    headers: new Headers(init.headers).entries(),
    body: init.body ?? null,
  };
  return nativeAsync<{ status: number; url: string; headers: [string, string][]; body: string }>("fetch", request).then(
    (r) => new Response(r.body, { status: r.status, url: r.url, headers: r.headers }),
    (e: Error) => {
      throw new TypeError(e.message);
    },
  );
}

// Les noms de ce module pour la déclaration globale (en tête du fichier).
const naflowFetch = fetch;
const NaflowHeaders = Headers;
type NaflowHeaders = Headers;
const NaflowResponse = Response;
type NaflowResponse = Response;
type NaflowRequestInit = RequestInit;

// Le `fetch` global, comme dans un navigateur ou Node : le code existant passe tel quel.
const g = globalThis as Record<string, unknown>;
if (typeof g.fetch !== "function") g.fetch = fetch;
if (typeof g.Headers !== "function") g.Headers = Headers;
if (typeof g.Response !== "function") g.Response = Response;

/** Système d'exploitation de l'appareil. */
export type Platform = "android" | "ios" | "linux" | "macos" | "windows" | "other";

/** Informations sur l'appareil. Un champ vaut `null` quand le système ne le fournit pas. */
export interface DeviceInfo {
  platform: Platform;
  /** Version du système : `"14"` (Android), `"17.2"` (iOS). */
  osVersion: string | null;
  /** Niveau d'API Android (`34` pour Android 14) ; `null` ailleurs. */
  androidApiLevel: number | null;
  manufacturer: string | null;
  model: string | null;
  /** Architecture du processeur : `"aarch64"`, `"x86_64"`… */
  arch: string;
  /** `true` dans un émulateur ou un simulateur ; `null` si inconnu ou sans objet. */
  isEmulator: boolean | null;
  /** Nom lisible : « Google Pixel 8 ». */
  displayName: string;
}

/** Module `device` (comme `expo-device`). */
export const device = {
  info: (): DeviceInfo => native<DeviceInfo>("device.info"),
};

/** Informations sur l'application. Un champ vaut `null` quand il est inconnu. */
export interface AppInfo {
  /** Identifiant : `"dev.naflow.demo"`. */
  id: string | null;
  /** Nom affiché sous l'icône. */
  name: string | null;
  /** Version lisible : `"1.4.0"`. */
  version: string | null;
  /** Numéro de build. */
  build: string | null;
  /** Commit git du build (fourni par `naflow build`). */
  commit: string | null;
  /** Date du build, `AAAA-MM-JJ` (fournie par `naflow build`). */
  buildDate: string | null;
}

/** Module `application` (comme `expo-application`). */
export const application = {
  info: (): AppInfo => native<AppInfo>("application.info"),
};

/** Permission du système. */
export type Permission =
  | "camera"
  | "microphone"
  | "location"
  | "locationBackground"
  | "notifications"
  | "contacts"
  | "calendar"
  | "mediaLibrary";

/** État d'une permission. */
export type PermissionStatus = "undetermined" | "granted" | "denied" | "deniedForever";

/**
 * Module `permissions`. `status` lit l'état sans rien afficher ; `request` affiche la demande
 * du système si besoin et donne la réponse de l'utilisateur :
 *
 * ```ts
 * if ((await permissions.request("camera")) === "granted") ouvrirLaCamera();
 * ```
 */
export const permissions = {
  status: (permission: Permission): PermissionStatus => native<PermissionStatus>("permissions.status", permission),
  request: (permission: Permission): Promise<PermissionStatus> =>
    nativeAsync<PermissionStatus>("permissions.request", permission),
};

/**
 * Module `clipboard` (comme `expo-clipboard` et `navigator.clipboard`) : texte du
 * presse-papiers. `getString` donne `null` s'il est vide.
 *
 * ```ts
 * await clipboard.setString(codePromo);
 * const colle = await clipboard.getString();
 * ```
 *
 * Disponible sur Android, sur le bureau et avec le téléphone simulé ; iOS arrive (B-073).
 */
export const clipboard = {
  getString: (): Promise<string | null> => nativeAsync<string | null>("clipboard.getString"),
  setString: (text: string): Promise<void> => nativeAsync<void>("clipboard.setString", text),
};

/** Force d'un choc. */
export type ImpactStyle = "light" | "medium" | "heavy";

/** Issue d'une action. */
export type NotificationFeedback = "success" | "warning" | "error";

/**
 * Module `haptics` (comme `expo-haptics`) : retour haptique, une vibration brève.
 *
 * ```ts
 * <Button onClick={() => { haptics.impact("light"); valider(); }}>OK</Button>
 * ```
 *
 * Un appareil sans vibreur (et le bureau) l'ignore sans erreur. Android et bureau ; iOS
 * arrive (B-073). Sur Android, ajoute `haptics = true` sous `[modules]` dans `naflow.toml`.
 */
export const haptics = {
  /** Un choc : bouton pressé, objet qui se pose (`"medium"` par défaut). */
  impact: (style: ImpactStyle = "medium"): void => {
    native<null>("haptics.impact", style);
  },
  /** L'issue d'une action (`"success"` par défaut). */
  notification: (kind: NotificationFeedback = "success"): void => {
    native<null>("haptics.notification", kind);
  },
  /** Le changement d'une sélection : un cran de sélecteur, une case cochée. */
  selection: (): void => {
    native<null>("haptics.selection");
  },
};

/**
 * Module `linking` (comme `Linking.openURL` d'Expo) : ouvre un lien dans l'app qui sait le
 * traiter (navigateur, téléphone, messagerie, autre app).
 *
 * ```ts
 * await linking.openURL("https://naflow.dev");
 * await linking.openURL("tel:+33123456789");
 * ```
 *
 * Les schémas dangereux (`javascript:`, `file:`, `content:`, `intent:`, `data:`…) sont
 * refusés : la promesse est rejetée, comme quand aucune app ne sait ouvrir le lien.
 *
 * `getInitialURL()` donne le lien qui a lancé l'app (`null` si elle a été ouverte
 * normalement), pour afficher le bon écran au démarrage. Sur Android, l'app reçoit les
 * liens de son schéma déclaré dans `naflow.toml` (`[liens] schema = "monapp"`).
 * Android et bureau ; iOS arrive (B-073).
 */
export const linking = {
  openURL: (url: string): Promise<void> => nativeAsync<null>("linking.openURL", url).then(() => undefined),
  getInitialURL: (): Promise<string | null> => nativeAsync<string | null>("linking.getInitialURL"),
};

/**
 * Module `keepAwake` (comme `expo-keep-awake`) : garde l'écran allumé tant que l'app est
 * affichée (vidéo, recette, itinéraire…). Aucune permission n'est nécessaire.
 *
 * ```ts
 * keepAwake.activate();
 * onCleanup(() => keepAwake.deactivate());
 * ```
 *
 * Android ; sans effet sur le bureau ; iOS arrive (B-073).
 */
export const keepAwake = {
  activate: (): void => {
    native<null>("keepAwake.activate");
  },
  deactivate: (): void => {
    native<null>("keepAwake.deactivate");
  },
};
