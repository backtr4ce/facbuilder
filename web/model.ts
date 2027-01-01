import library from "./profiles.json" with { type: "json" };
export type Profile = (typeof library.profiles)["Manufacturing"];
export const profiles: Record<string, Profile> = library.profiles;
export const defaultProfile = profiles[library.defaultProfile];
export type Site = [number, number];
export type Position = [number, number, number];

export interface Block {
  pos: Position;
  id: string;
  layer: string;
  properties: Record<string, string>;
}

export interface Portal {
  io?: {
    name: string;
    flow: "input" | "output";
    side: "Auto" | "North" | "South" | "East" | "West";
  };
  kind: string;
  profileDefault?: boolean;
  at: Site | null;
  width: number;
  height: number;
  sill: number;
  sealed: boolean;
}

export interface WallRun {
  cells: Site[];
  outward: Site;
  eave: number;
  access: ("Clear" | "Shared" | "Blocked")[];
}
export interface Design {
  walls: WallRun[];
  apertures: Site[][];
  palette: Record<string, string>;
  blocks: Block[];
  zones: Position[];
  ports: Portal[];
  warnings: string[];
  nbt: string | null;
}

export interface Layer {
  enabled: boolean;
  count?: number | null;
  beside?: boolean;
  seed: number;
  frozen_seed?: number;
  amount: number;
  locked: boolean;
}

export interface Plan {
  seed?: number;
  yard?: Site[];
  framing?: {
    spread_footings?: boolean;
    material?: string;
    style?: string;
    spacing?: number;
    span?: number;
    depth?: number;
  };
  stacks?: { side?: string; size?: string; gap?: number; yard_depth?: number };
  cells: Position[];
  excluded: Site[];
  zones: Record<number, { height: number; roof: string }>;
  profile: Profile;
  clearance: number;
  allowance: number;
  expand: boolean;
  layers: Record<string, Layer>;
  windows: number;
  columns: boolean;
  ports: Portal[];
  complexity: number;
  palette_seed?: number;
  palette: Record<string, string>;
  edits: Block[];
  permitted?: string[];
  locked_blocks?: Record<string, Block[]>;
}

function layer(amount: number, enabled = true): Layer {
  return { enabled, seed: 0, amount, locked: false };
}

export function initialPlan(): Plan {
  const cells: Position[] = [];
  for (let x = 0; x < 29; x++) {
    const depth = x < 10 ? 23 : 15;
    for (let z = 0; z < depth; z++) {
      cells.push([x, z, 0]);
    }
  }

  return {
    cells,
    excluded: [],
    yard: [],
    stacks: { yard_depth: 7 },
    zones: {},
    profile: structuredClone(defaultProfile),
    clearance: 8,
    allowance: 2,
    expand: false,
    layers: {
      shell: layer(0),
      roof: layer(2),
      openings: layer(100),
      foundation: layer(1),
      supports: layer(4, false),
      floor: layer(5, false),
      partitions: layer(3, false),
      details: layer(10),
    },
    windows: 3,
    columns: true,
    ports: [
      {
        ...defaultProfile.entrance,
        profileDefault: true,
        at: null,

        sealed: false,
        sill: 0,
      },
    ],
    complexity: 2,
    seed: 0,
    palette: {},
    edits: [],
  };
}

export async function generate(
  plan: Plan,
  signal: AbortSignal,
  download = false,
): Promise<Design> {
  const response = await fetch("/api/design", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ plan, download }),
    signal,
  });
  if (!response.ok) {
    const body = await response.text();
    let message = body;
    try {
      const error = JSON.parse(body);
      message = error.data?.ServerError?.message ?? error.message ?? body;
    } catch {
      // The server can also return plain text for transport errors.
    }
    throw new Error(
      message || `Generation request failed (HTTP ${response.status}).`,
    );
  }
  return response.json();
}
