import { z } from "./schema";
import { method, requireNode } from "./protocol";
import { serialize, bytesToBase64, base64ToBytes, MIME_BY_FORMAT } from "./serialize";

const loadedFonts = new Set<string>();

async function loadFontCached(font: { family: string; style: string }) {
  const key = `${font.family}::${font.style}`;
  if (loadedFonts.has(key)) return;
  await figma.loadFontAsync(font);
  loadedFonts.add(key);
}

const parentOf = async (parentId?: string) => {
  if (!parentId) return figma.currentPage;
  const node = await requireNode<SceneNode | PageNode>(parentId);
  if (node.type === "PAGE" && typeof node.loadAsync === "function") await node.loadAsync();
  if (!("appendChild" in node)) throw new Error(`node ${parentId} cannot have children`);
  return node as (SceneNode | PageNode) & { appendChild: (n: BaseNode) => void };
};

const xy = (params: { x?: number; y?: number }, node: { x: number; y: number }) => {
  if (params.x !== undefined) node.x = params.x;
  if (params.y !== undefined) node.y = params.y;
};

export const createFrame = method(
  z.object({
    parentId: z.string().optional(),
    name: z.string().optional(),
    width: z.number().default(100),
    height: z.number().default(100),
    x: z.number().optional(),
    y: z.number().optional(),
    fills: z.any().optional(),
    cornerRadius: z.number().optional(),
    layoutMode: z.enum(["NONE", "HORIZONTAL", "VERTICAL"]).optional(),
    itemSpacing: z.number().optional(),
    paddingLeft: z.number().optional(),
    paddingRight: z.number().optional(),
    paddingTop: z.number().optional(),
    paddingBottom: z.number().optional(),
    primaryAxisAlignItems: z.enum(["MIN", "MAX", "CENTER", "SPACE_BETWEEN"]).optional(),
    counterAxisAlignItems: z.enum(["MIN", "MAX", "CENTER", "BASELINE"]).optional(),
  }),
  async (p) => {
    const parent = await parentOf(p.parentId);
    const frame = figma.createFrame();
    frame.name = p.name ?? "Frame";
    frame.resize(p.width, p.height);
    xy(p, frame);
    if (p.fills) frame.fills = p.fills;
    if (p.cornerRadius !== undefined) frame.cornerRadius = p.cornerRadius;
    if (p.layoutMode && p.layoutMode !== "NONE") {
      frame.layoutMode = p.layoutMode;
      frame.primaryAxisSizingMode = "FIXED";
      frame.counterAxisSizingMode = "FIXED";
      frame.resize(p.width, p.height);
      for (const [key, value] of Object.entries(p) as [string, number | string | undefined][]) {
        if (value === undefined || !["itemSpacing", "paddingLeft", "paddingRight", "paddingTop", "paddingBottom", "primaryAxisAlignItems", "counterAxisAlignItems"].includes(key)) continue;
        (frame as unknown as Record<string, unknown>)[key] = value;
      }
    }
    parent.appendChild(frame);
    return { id: frame.id, name: frame.name };
  },
);

export const createText = method(
  z.object({
    parentId: z.string().optional(),
    name: z.string().optional(),
    fontName: z.object({ family: z.string(), style: z.string() }).optional(),
    characters: z.string().default(""),
    fontSize: z.number().optional(),
    fills: z.any().optional(),
    textAlignHorizontal: z.enum(["LEFT", "CENTER", "RIGHT", "JUSTIFIED"]).optional(),
    textAutoResize: z.enum(["NONE", "WIDTH_AND_HEIGHT", "HEIGHT", "TRUNCATE"]).optional(),
    width: z.number().optional(),
    height: z.number().optional(),
    x: z.number().optional(),
    y: z.number().optional(),
  }),
  async (p) => {
    const parent = await parentOf(p.parentId);
    const font = p.fontName ?? { family: "Inter", style: "Regular" };
    await loadFontCached(font);
    const text = figma.createText();
    text.name = p.name ?? "Text";
    text.fontName = font;
    text.characters = p.characters;
    if (p.fontSize !== undefined) text.fontSize = p.fontSize;
    if (p.fills) text.fills = p.fills;
    if (p.textAlignHorizontal) text.textAlignHorizontal = p.textAlignHorizontal;
    if (p.textAutoResize) text.textAutoResize = p.textAutoResize;
    if (p.width !== undefined || p.height !== undefined) {
      if (!p.textAutoResize) text.textAutoResize = p.height !== undefined ? "NONE" : "HEIGHT";
      text.resize(p.width ?? Math.max(text.width, 0.01), p.height ?? Math.max(text.height, 0.01));
    }
    xy(p, text);
    parent.appendChild(text);
    return { id: text.id, name: text.name };
  },
);

export const setProperties = method(
  z.object({ nodeId: z.string(), properties: z.record(z.any()) }),
  async ({ nodeId, properties }) => {
    const node = await requireNode(nodeId);
    const forbidden = new Set(["__proto__", "constructor", "prototype"]);
    const applied = Object.keys(properties);
    for (const [key, value] of Object.entries(properties)) {
      if (forbidden.has(key) || !(key in node)) {
        throw new Error(`unknown or unsupported property "${key}" on ${node.type} (${node.id})`);
      }
      (node as unknown as Record<string, unknown>)[key] = value;
    }
    return { id: node.id, applied };
  },
);

export const deleteNode = method(z.object({ nodeId: z.string() }), async ({ nodeId }) => {
  const node = await requireNode(nodeId);
  const type = node.type;
  node.remove();
  return { removed: nodeId, type };
});

export const cloneNode = method(
  z.object({ nodeId: z.string(), parentId: z.string().optional(), x: z.number().optional(), y: z.number().optional() }),
  async ({ nodeId, parentId, ...pos }) => {
    const node = await requireNode<SceneNode>(nodeId);
    const copy = node.clone();
    const parent = parentId ? await parentOf(parentId) : node.parent;
    if (!parent) throw new Error(`no node ${parentId}`);
    (parent as SceneNode & { appendChild: (n: BaseNode) => void }).appendChild(copy);
    xy(pos, copy);
    return { id: copy.id, name: copy.name };
  },
);

export const setImageFill = method(
  z.object({ nodeId: z.string(), base64: z.string(), scaleMode: z.enum(["FILL", "FIT", "CROP", "TILE"]).default("FILL") }),
  async ({ nodeId, base64, scaleMode }) => {
    const node = await requireNode(nodeId);
    if (!("fills" in node)) throw new Error(`node ${nodeId} (${node.type}) has no fills`);
    const image = figma.createImage(base64ToBytes(base64));
    (node as unknown as { fills: Paint[] }).fills = [
      { type: "IMAGE", imageHash: image.hash, scaleMode },
    ];
    return { id: node.id, imageHash: image.hash, scaleMode };
  },
);

export const setEffects = method(
  z.object({ nodeId: z.string(), effects: z.array(z.any()) }),
  async ({ nodeId, effects }) => {
    const node = await requireNode(nodeId);
    if (!("effects" in node)) throw new Error(`node ${nodeId} (${node.type}) has no effects`);
    (node as unknown as { effects: Effect[] }).effects = effects;
    return { id: node.id, effects: serialize((node as unknown as { effects: Effect[] }).effects) };
  },
);

export const setFills = method(
  z.object({ nodeId: z.string(), fills: z.array(z.any()) }),
  async ({ nodeId, fills }) => {
    const node = await requireNode(nodeId);
    if (!("fills" in node)) throw new Error(`node ${nodeId} (${node.type}) has no fills`);
    (node as unknown as { fills: Paint[] }).fills = fills;
    return { id: node.id, fills: serialize((node as unknown as { fills: Paint[] }).fills) };
  },
);

export const setStrokes = method(
  z.object({ nodeId: z.string(), strokes: z.array(z.any()), strokeWeight: z.number().min(0).optional() }),
  async ({ nodeId, strokes, strokeWeight }) => {
    const node = await requireNode(nodeId);
    if (!("strokes" in node)) throw new Error(`node ${nodeId} (${node.type}) has no strokes`);
    (node as unknown as { strokes: Paint[] }).strokes = strokes;
    if (strokeWeight !== undefined && "strokeWeight" in node) {
      (node as unknown as { strokeWeight: number }).strokeWeight = strokeWeight;
    }
    return {
      id: node.id,
      strokes: serialize((node as unknown as { strokes: Paint[] }).strokes),
      strokeWeight: "strokeWeight" in node ? (node as unknown as { strokeWeight: number | symbol }).strokeWeight === figma.mixed ? "mixed" : (node as unknown as { strokeWeight: number }).strokeWeight : undefined,
    };
  },
);

export const importComponent = method(
  z.object({ componentKey: z.string(), parentId: z.string().optional(), x: z.number().optional(), y: z.number().optional() }),
  async ({ componentKey, parentId, ...pos }) => {
    const component = await figma.importComponentByKeyAsync(componentKey);
    const instance = component.createInstance();
    const parent = await parentOf(parentId);
    parent.appendChild(instance);
    xy(pos, instance);
    return { id: instance.id, name: instance.name, componentKey };
  },
);

function serializeSelectedNode(n: SceneNode): Record<string, unknown> {
  const base: Record<string, unknown> = {
    id: n.id,
    name: n.name,
    type: n.type,
    visible: n.visible,
    locked: n.locked,
    x: Math.round(n.x),
    y: Math.round(n.y),
    width: Math.round(n.width),
    height: Math.round(n.height),
    rotation: "rotation" in n ? Math.round(n.rotation || 0) : 0,
  };

  if (n.parent) {
    base.parentId = n.parent.id;
    base.parentName = n.parent.name;
    base.parentType = n.parent.type;
  }

  let curr: BaseNode | null = n;
  const ancestors: Array<{ id: string; name: string; type: string }> = [];
  while (curr && curr.parent && curr.parent.type !== "DOCUMENT") {
    ancestors.unshift({ id: curr.parent.id, name: curr.parent.name, type: curr.parent.type });
    if (curr.parent.type === "PAGE") {
      base.topLevelFrame = { id: curr.id, name: curr.name, type: curr.type };
      break;
    }
    curr = curr.parent;
  }
  base.ancestorPath = ancestors.map((a) => a.name).join(" > ");

  if (n.type === "TEXT") {
    base.characters = n.characters;
    base.fontSize = typeof n.fontSize === "number" ? n.fontSize : "mixed";
    base.fontName = n.fontName === figma.mixed ? "mixed" : serialize(n.fontName);
    base.textAlignHorizontal = n.textAlignHorizontal;
    base.textAlignVertical = n.textAlignVertical;
    base.textAutoResize = n.textAutoResize;
  }

  if ("layoutMode" in n) {
    base.layoutMode = n.layoutMode;
    base.primaryAxisAlignItems = n.primaryAxisAlignItems;
    base.counterAxisAlignItems = n.counterAxisAlignItems;
    base.itemSpacing = n.itemSpacing;
    base.paddingLeft = n.paddingLeft;
    base.paddingRight = n.paddingRight;
    base.paddingTop = n.paddingTop;
    base.paddingBottom = n.paddingBottom;
  }

  if ("cornerRadius" in n && typeof n.cornerRadius === "number") {
    base.cornerRadius = n.cornerRadius;
  }

  if ("fills" in n && Array.isArray(n.fills)) {
    base.fills = serialize(n.fills);
  }
  if ("strokes" in n && Array.isArray(n.strokes)) {
    base.strokes = serialize(n.strokes);
    base.strokeWeight = n.strokeWeight === figma.mixed ? "mixed" : n.strokeWeight;
  }
  if ("effects" in n && Array.isArray(n.effects)) {
    base.effects = serialize(n.effects);
  }
  if ("opacity" in n && typeof n.opacity === "number") {
    base.opacity = n.opacity;
  }

  if ("children" in n && Array.isArray(n.children)) {
    base.childrenCount = n.children.length;
    base.children = n.children.map((c) => ({
      id: c.id,
      name: c.name,
      type: c.type,
      x: Math.round(c.x),
      y: Math.round(c.y),
      width: Math.round(c.width),
      height: Math.round(c.height),
      characters: c.type === "TEXT" ? c.characters : undefined,
    }));
  }

  return base;
}

export const getSelection = method(z.object({}), () => {
  const selection = figma.currentPage.selection;
  return {
    count: selection.length,
    page: figma.currentPage.name,
    nodes: selection.map((n) => serializeSelectedNode(n)),
  };
});

export const setSelection = method(
  z.object({ nodeIds: z.array(z.string()) }),
  async ({ nodeIds }) => {
    const nodes: SceneNode[] = [];
    for (const id of nodeIds) nodes.push(await requireNode<SceneNode>(id));
    figma.currentPage.selection = nodes;
    if (nodes.length > 0) figma.viewport.scrollAndZoomIntoView(nodes);
    return { selected: nodes.map((n) => n.id) };
  },
);

const MAX_DIM = 2048;
const MAX_PNG_BYTES = 3_500_000;

export const screenshot = method(
  z.object({
    nodeId: z.string().optional(),
    viewport: z.boolean().optional(),
    format: z.enum(["png", "jpg"]).default("png"),
    scale: z.number().positive().default(1),
  }),
  async ({ nodeId, viewport, format, scale }) => {
    let node: PageNode | SceneNode = figma.currentPage;
    const notes: string[] = [];
    let constraint: ExportSettingsImage["constraint"];

    if (nodeId) {
      node = await requireNode<SceneNode>(nodeId);
      if ("width" in node && "height" in node && node.width > 0 && node.height > 0) {
        const maxSide = Math.max(node.width, node.height);
        if (maxSide * scale > MAX_DIM) {
          const clamped = Math.max(0.05, MAX_DIM / maxSide);
          notes.push(`auto-scaled from ${scale} to ${clamped.toFixed(2)} (max ${MAX_DIM}px)`);
          constraint = { type: "SCALE", value: clamped };
        } else {
          constraint = { type: "SCALE", value: scale };
        }
      } else {
        constraint = { type: "SCALE", value: scale };
      }
    } else {
      if (figma.currentPage.children.filter((c) => c.visible).length === 0) {
        throw new Error("page is empty");
      }
      if (viewport) notes.push("viewport export approximated by rendering all top-level nodes");
      notes.push("page export clamped to width 1600px");
      constraint = { type: "WIDTH", value: 1600 };
    }

    let figFormat = format.toUpperCase() as "PNG" | "JPG";
    let bytes = await node.exportAsync({ format: figFormat, constraint });
    if (figFormat === "PNG" && bytes.length > MAX_PNG_BYTES) {
      figFormat = "JPG";
      bytes = await node.exportAsync({ format: "JPG", constraint });
      notes.push("auto-switched to JPG due to large PNG payload");
    }

    return {
      data: bytesToBase64(bytes),
      mimeType: MIME_BY_FORMAT[figFormat],
      note: notes.length > 0 ? notes.join("; ") : null,
    };
  },
);

const EXPORT_FORMATS = ["png", "jpg", "svg", "pdf"] as const;

export const exportNode = method(
  z.object({
    nodeId: z.string(),
    format: z.enum(EXPORT_FORMATS).default("png"),
    scale: z.number().positive().default(2),
  }),
  async ({ nodeId, format, scale }) => {
    const node = await requireNode<SceneNode | PageNode>(nodeId);
    const figFormat = format.toUpperCase() as "PNG" | "JPG" | "SVG" | "PDF";
    const settings: ExportSettings =
      figFormat === "PNG" || figFormat === "JPG"
        ? {
            format: figFormat,
            constraint: {
              type: "SCALE",
              value:
                "width" in node && "height" in node && node.width > 0 && node.height > 0
                  ? Math.min(scale, Math.max(0.05, MAX_DIM / Math.max(node.width, node.height)))
                  : scale,
            },
          }
        : { format: figFormat };
    const bytes = await node.exportAsync(settings);
    if (bytes.length > MAX_PNG_BYTES && (figFormat === "PNG" || figFormat === "JPG")) {
      throw new Error(`exported ${figFormat} exceeds ${MAX_PNG_BYTES} bytes; use smaller scale`);
    }
    return { data: bytesToBase64(bytes), mimeType: MIME_BY_FORMAT[figFormat] };
  },
);

export const notify = method(z.object({ message: z.string() }), ({ message }) => {
  figma.notify(message);
  return null;
});

export const ping = method(z.object({}), () => ({
  file: figma.root.name,
  page: figma.currentPage.name,
}));

const hexToRgb = (h: string) => {
  const raw = h.trim().replace(/^#/, "").toLowerCase();
  const c = /^[0-9a-f]{3}$/.test(raw) ? raw[0] + raw[0] + raw[1] + raw[1] + raw[2] + raw[2] : raw;
  if (!/^[0-9a-f]{6}$/.test(c)) throw new Error(`invalid hex color: ${h}`);
  return {
    r: parseInt(c.slice(0, 2), 16) / 255,
    g: parseInt(c.slice(2, 4), 16) / 255,
    b: parseInt(c.slice(4, 6), 16) / 255,
  };
};

const BRIDGE_HELPERS = {
  hex: hexToRgb,
  font: (family: string, style = "Regular") => loadFontCached({ family, style }),
  solid: (h: string, opacity?: number): Paint[] => [
    { type: "SOLID", color: hexToRgb(h), ...(opacity !== undefined ? { opacity } : {}) },
  ],
  shadow: (dx = 0, dy = 4, blur = 12, color = "#000000", alpha = 0.15): Effect[] => [
    {
      type: "DROP_SHADOW",
      color: { ...hexToRgb(color), a: alpha },
      offset: { x: dx, y: dy },
      radius: blur,
      spread: 0,
      visible: true,
      blendMode: "NORMAL",
    },
  ],
  frame: (
    parent: (BaseNode & ChildrenMixin) | null,
    o: {
      name?: string; x?: number; y?: number; w?: number; h?: number;
      fill?: string; radius?: number; stroke?: string; strokeWeight?: number;
      layout?: "HORIZONTAL" | "VERTICAL" | "NONE"; gap?: number;
      pad?: number; px?: number; py?: number; clip?: boolean; shadow?: Effect[];
    } = {},
  ) => {
    const f = figma.createFrame();
    if (o.name) f.name = o.name;
    if (o.w !== undefined || o.h !== undefined) f.resize(o.w ?? 100, o.h ?? 100);
    if (o.x !== undefined) f.x = o.x;
    if (o.y !== undefined) f.y = o.y;
    if (o.fill) f.fills = BRIDGE_HELPERS.solid(o.fill);
    if (o.radius !== undefined) f.cornerRadius = o.radius;
    if (o.stroke) {
      f.strokes = BRIDGE_HELPERS.solid(o.stroke);
      f.strokeWeight = o.strokeWeight ?? 1;
    }
    if (o.layout && o.layout !== "NONE") {
      f.layoutMode = o.layout;
      if (o.w !== undefined || o.h !== undefined) {
        f.primaryAxisSizingMode = "FIXED";
        f.counterAxisSizingMode = "FIXED";
        f.resize(o.w ?? 100, o.h ?? 100);
      }
      if (o.gap !== undefined) f.itemSpacing = o.gap;
      if (o.pad !== undefined) f.paddingLeft = f.paddingRight = f.paddingTop = f.paddingBottom = o.pad;
      if (o.px !== undefined) f.paddingLeft = f.paddingRight = o.px;
      if (o.py !== undefined) f.paddingTop = f.paddingBottom = o.py;
    }
    if (o.clip !== undefined) f.clipsContent = o.clip;
    if (o.shadow) f.effects = o.shadow;
    (parent ?? figma.currentPage).appendChild(f);
    return f;
  },
  text: async (
    parent: (BaseNode & ChildrenMixin) | null,
    str: string,
    o: {
      name?: string; x?: number; y?: number; size?: number;
      family?: string; style?: string; fill?: string; w?: number;
      align?: "LEFT" | "CENTER" | "RIGHT" | "JUSTIFIED";
    } = {},
  ) => {
    const fn = { family: o.family ?? "Inter", style: o.style ?? "Regular" };
    await loadFontCached(fn);
    const t = figma.createText();
    t.fontName = fn;
    t.characters = str;
    if (o.name) t.name = o.name;
    if (o.size !== undefined) t.fontSize = o.size;
    if (o.fill) t.fills = BRIDGE_HELPERS.solid(o.fill);
    if (o.align) t.textAlignHorizontal = o.align;
    if (o.w !== undefined) {
      t.textAutoResize = "HEIGHT";
      t.resize(o.w, t.height);
    }
    if (o.x !== undefined) t.x = o.x;
    if (o.y !== undefined) t.y = o.y;
    (parent ?? figma.currentPage).appendChild(t);
    return t;
  },
  rect: (
    parent: (BaseNode & ChildrenMixin) | null,
    o: {
      name?: string; x?: number; y?: number; w?: number; h?: number;
      fill?: string; radius?: number; stroke?: string; strokeWeight?: number; shadow?: Effect[];
    } = {},
  ) => {
    const r = figma.createRectangle();
    if (o.name) r.name = o.name;
    r.resize(o.w ?? 100, o.h ?? 100);
    if (o.x !== undefined) r.x = o.x;
    if (o.y !== undefined) r.y = o.y;
    if (o.fill) r.fills = BRIDGE_HELPERS.solid(o.fill);
    if (o.radius !== undefined) r.cornerRadius = o.radius;
    if (o.stroke) {
      r.strokes = BRIDGE_HELPERS.solid(o.stroke);
      r.strokeWeight = o.strokeWeight ?? 1;
    }
    if (o.shadow) r.effects = o.shadow;
    (parent ?? figma.currentPage).appendChild(r);
    return r;
  },
  overlaps: (root: BaseNode & ChildrenMixin) => {
    const boxes = root.children
      .filter((c) => "absoluteBoundingBox" in c && c.visible && (c as SceneNode).absoluteBoundingBox)
      .map((c) => ({ id: c.id, name: c.name, b: (c as SceneNode).absoluteBoundingBox! }));
    const hits: Array<{ a: string; b: string }> = [];
    for (let i = 0; i < boxes.length; i++) {
      for (let j = i + 1; j < boxes.length; j++) {
        const A = boxes[i].b;
        const B = boxes[j].b;
        if (A.x < B.x + B.width && A.x + A.width > B.x && A.y < B.y + B.height && A.y + A.height > B.y) {
          hits.push({ a: `${boxes[i].name}(${boxes[i].id})`, b: `${boxes[j].name}(${boxes[j].id})` });
        }
      }
    }
    return hits;
  },
};

export const execute = method(z.object({ code: z.string() }), async ({ code }) => {
  const fn = new Function("figma", "$", `"use strict";\nreturn (async () => {\n${code}\n})();`);
  return { value: serialize(await fn(figma, BRIDGE_HELPERS)) };
});

