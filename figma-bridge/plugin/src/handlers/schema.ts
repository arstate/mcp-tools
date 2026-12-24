// Minimal Zod-compatible validator. Figma's plugin sandbox has no BigInt,
// which zod v4 touches at module scope, so the real library cannot load here.

export type Issue = { path: string; message: string };

export interface Schema<T = unknown> {
  parse(value: unknown): T;
  safeParse(value: unknown): { success: true; data: T } | { success: false; error: { issues: Issue[] } };
  optional(): Schema<T | undefined>;
  nullable(): Schema<T | null>;
  default(value: T): Schema<T>;
}

export interface NumberSchema extends Schema<number> {
  positive(): NumberSchema;
  int(): NumberSchema;
  min(bound: number): NumberSchema;
}

type Inner = (value: unknown, path: string, issues: Issue[]) => unknown;

function make<T>(inner: Inner): Schema<T> {
  const run = (value: unknown, path: string, issues: Issue[]): T => {
    if (issues.length > 0) throw issues;
    return inner(value, path, issues) as T;
  };
  const schema: Schema<T> = {
    parse: (value) => {
      const issues: Issue[] = [];
      return run(value, "", issues);
    },
    safeParse: (value) => {
      try {
        return { success: true, data: schema.parse(value) };
      } catch (issues) {
        if (Array.isArray(issues)) {
          return { success: false, error: { issues: issues as Issue[] } };
        }
        return {
          success: false,
          error: { issues: [{ path: "", message: issues instanceof Error ? issues.message : String(issues) }] },
        };
      }
    },
    optional: () => make<T | undefined>((value, path, issues) =>
      value === undefined ? undefined : run(value, path, issues)),
    nullable: () => make<T | null>((value, path, issues) =>
      value === null ? null : run(value, path, issues)),
    default: (fallback: T) => make<T>((value, path, issues) =>
      value === undefined ? fallback : run(value, path, issues)),
  };
  return schema;
}

const joinPath = (...parts: Array<string | number>) =>
  parts.map(String).filter(Boolean).join(".");

function fail(path: string, message: string): never {
  throw [{ path, message }];
}

export const z = {
  string: () => make<string>((value, path) => {
    if (typeof value !== "string") fail(path, "expected string");
    return value;
  }),
  number: (): NumberSchema => {
    const build = (checks: Array<(value: number, path: string) => void>): NumberSchema => {
      const num = make<number>((value, path) => {
        if (typeof value !== "number" || !Number.isFinite(value)) fail(path, "expected finite number");
        for (const check of checks) check(value, path);
        return value;
      }) as NumberSchema;
      num.positive = () =>
        build([...checks, (value, path) => { if (value <= 0) fail(path, "expected positive number"); }]);
      num.int = () =>
        build([...checks, (value, path) => { if (!Number.isInteger(value)) fail(path, "expected integer"); }]);
      num.min = (bound: number) =>
        build([...checks, (value, path) => { if (value < bound) fail(path, `expected number >= ${bound}`); }]);
      return num;
    };
    return build([]);
  },
  boolean: () => make<boolean>((value, path) => {
    if (typeof value !== "boolean") fail(path, "expected boolean");
    return value;
  }),
  any: () => make<any>((value) => value),
  enum: <U extends string>(values: readonly U[]) =>
    make<U>((value, path) => {
      if (typeof value !== "string" || !(values as readonly string[]).includes(value)) fail(path, `expected one of ${values.join(", ")}`);
      return value;
    }),
  array: <T>(item: Schema<T>) =>
    make<T[]>((value, path, issues) => {
      if (!Array.isArray(value)) fail(path, "expected array");
      return value.map((entry, i) => {
        try {
          return item.parse(entry);
        } catch (caught) {
          const list = Array.isArray(caught)
            ? (caught as Issue[])
            : [{ path: "", message: caught instanceof Error ? caught.message : String(caught) }];
          issues.push(...list.map((issue) => ({ ...issue, path: joinPath(path, i, issue.path) })));
          throw issues;
        }
      });
    }),
  record: (valueSchema: Schema<unknown>) =>
    make<Record<string, unknown>>((value, path, issues) => {
      if (typeof value !== "object" || value === null || Array.isArray(value)) fail(path, "expected object");
      const out: Record<string, unknown> = {};
      for (const [key, entry] of Object.entries(value)) {
        try {
          out[key] = valueSchema.parse(entry);
        } catch (caught) {
          const list = Array.isArray(caught)
            ? (caught as Issue[])
            : [{ path: "", message: caught instanceof Error ? caught.message : String(caught) }];
          issues.push(...list.map((issue) => ({ ...issue, path: joinPath(path, key, issue.path) })));
          throw issues;
        }
      }
      return out;
    }),
  object: <T extends Record<string, Schema<unknown>>>(shape: T) =>
    make<{ [K in keyof T]: T[K] extends Schema<infer U> ? U : never }>((value, path, issues) => {
      if (typeof value !== "object" || value === null || Array.isArray(value)) fail(path, "expected object");
      const out: Record<string, unknown> = {};
      for (const [key, fieldSchema] of Object.entries(shape)) {
        try {
          out[key] = fieldSchema.parse((value as Record<string, unknown>)[key]);
        } catch (caught) {
          const list = Array.isArray(caught)
            ? (caught as Issue[])
            : [{ path: "", message: caught instanceof Error ? caught.message : String(caught) }];
          issues.push(...list.map((issue) => ({ ...issue, path: joinPath(path, key, issue.path) })));
          throw issues;
        }
      }
      return out as never;
    }),
};
