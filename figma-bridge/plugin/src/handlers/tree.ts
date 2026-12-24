import { z } from "./schema";
import * as R from "remeda";
import { method, requireNode } from "./protocol";
import { serialize } from "./serialize";

const TEXT_PREVIEW = 120;

const preview = (s: string, max: number) => (s.length > max ? `${s.slice(0, max)}…` : s);

export const getTree = method(
  z.object({
    nodeId: z.string().optional(),
    maxDepth: z.number().int().min(0).default(6),
    filter: z.string().optional(),
  }),
  async ({ nodeId, maxDepth, filter }) => {
    let re: RegExp | null = null;
    if (filter) {
      try {
        re = new RegExp(filter);
      } catch (err) {
        throw new Error(`invalid filter regex "${filter}": ${err instanceof Error ? err.message : String(err)}`);
      }
    }
    if (!nodeId) await figma.loadAllPagesAsync();
    const root = nodeId ? await requireNode(nodeId) : figma.root;
    if (root.type === "PAGE" && typeof root.loadAsync === "function") await root.loadAsync();
    return summarize(root, 0, maxDepth, re);
  },
);

function summarize(node: BaseNode, depth: number, maxDepth: number, filter: RegExp | null): unknown {
  const out: Record<string, unknown> = { id: node.id, name: node.name, type: node.type };
  if (node.type === "TEXT") {
    const chars = (node as TextNode).characters;
    out.characters = preview(chars, TEXT_PREVIEW);
  }
  if ("width" in node) {
    out.width = R.round((node as SceneNode).width, 0);
    out.height = R.round((node as SceneNode).height, 0);
  }
  if ("visible" in node && !node.visible) out.visible = false;
  if ("children" in node) {
    if (depth < maxDepth) {
      if (filter) {
        const kids: unknown[] = [];
        for (const c of node.children) {
          if (c.type === "PAGE" || filter.test(c.type)) {
            kids.push(summarize(c, depth + 1, maxDepth, filter));
          } else if ("children" in c) {
            const sub = summarize(c, depth + 1, maxDepth, filter) as { children?: unknown[] };
            if (sub.children && sub.children.length > 0) kids.push(sub);
          }
        }
        out.children = kids;
      } else {
        out.children = node.children.map((c) => summarize(c, depth + 1, maxDepth, null));
      }
    } else {
      out.truncated = true;
      out.childCount = node.children.length;
    }
  }
  return out;
}

const NODE_KEYS = [
  "x", "y", "width", "height", "rotation", "blendMode", "clipsContent",
  "fills", "strokes", "strokeWeight", "effects", "constraints", "layoutMode",
  "primaryAxisAlignItems", "counterAxisAlignItems", "itemSpacing",
  "paddingLeft", "paddingRight", "paddingTop", "paddingBottom",
  "cornerRadius", "opacity", "visible", "characters", "fontSize",
  "fontName", "textAlignHorizontal", "textAlignVertical", "lineHeight", "letterSpacing",
] as const;

export const getNode = method(z.object({ nodeId: z.string() }), async ({ nodeId }) => {
  const node = await requireNode(nodeId);
  if (node.type === "PAGE" && typeof node.loadAsync === "function") await node.loadAsync();
  const out: Record<string, unknown> = { id: node.id, name: node.name, type: node.type };
  const rec = node as unknown as Record<string, unknown>;
  for (const key of NODE_KEYS) {
    try {
      if (rec[key] !== undefined) out[key] = serialize(rec[key]);
    } catch {}
  }
  for (const key of ["absoluteTransform", "absoluteBoundingBox"] as const) {
    try {
      out[key] = rec[key];
    } catch {}
  }
  if ("children" in node) {
    out.children = node.children.map((c) => ({ id: c.id, name: c.name, type: c.type }));
  }
  return out;
});