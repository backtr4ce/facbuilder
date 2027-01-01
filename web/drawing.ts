import { action, choice, element, integer, row, toggle } from "./controls";
import type { Plan, Portal, Position, Site, WallRun } from "./model";

const connectionSizes: Record<string, Site> = {
  Pedestrian: [2, 3],
  Freight: [5, 5],
  Rail: [7, 6],
  Conveyor: [3, 2],
  Shaft: [1, 1],
  Pipe: [1, 1],
  Cable: [1, 1],
  Custom: [3, 3],
};

const roofs = [
  "Auto",
  "Gable",
  "DoubleGable",
  "Gambrel",
  "Shed",
  "Monitor",
  "Sawtooth",
  "Flat",
];
const colors = ["#a7c6b9", "#c3c7e1", "#f3cc92", "#dda49e", "#c9d5a4"];

export class Drawing {
  readonly canvas = element<HTMLCanvasElement>("drawing");
  private context = this.canvas.getContext("2d")!;
  private scale = 18;
  private center: Site = [14, 11];
  private origin?: Site;
  private cursor?: Site;
  private pan?: Site;
  private tool = "Interior";
  private zone = 1;
  private resolved: Position[] = [];
  private proposals: Portal[] = [];
  private apertures: Site[][] = [];
  private walls: WallRun[] = [];
  private removeMode = false;
  private candidates = new Map<string, { wall: WallRun; start: number }>();
  private hit = new Map<string, number>();
  private connection: Portal = {
    at: null,
    kind: "Pedestrian",
    width: 2,
    height: 3,
    sill: 0,
    sealed: false,
  };

  constructor(
    private plan: () => Plan,
    private update: (edit: (plan: Plan) => void) => void,
  ) {
    new ResizeObserver(() => this.draw()).observe(this.canvas);
    this.canvas.oncontextmenu = (event) => event.preventDefault();
    this.canvas.onpointerdown = (event) => {
      if (!element("progress").hidden && this.tool !== "Pan") return;
      this.canvas.setPointerCapture(event.pointerId);
      if (this.tool === "Connection" && event.button === 2) {
        this.removeAt(this.position(event));
        return;
      }
      if (event.button !== 0 || this.tool === "Pan") {
        this.pan = [event.clientX, event.clientY];
      } else {
        this.origin = this.position(event);
      }
    };
    this.canvas.onpointermove = (event) => {
      if (this.pan) {
        this.center[0] -= (event.clientX - this.pan[0]) / this.scale;
        this.center[1] -= (event.clientY - this.pan[1]) / this.scale;
        this.pan = [event.clientX, event.clientY];
      }
      this.cursor = this.position(event);
      this.draw();
    };
    this.canvas.onpointerup = (event) => {
      this.pan = undefined;
      const start = this.origin;
      this.origin = undefined;
      if (start) this.paint(start, this.position(event));
    };
    this.canvas.onpointercancel = () => {
      this.origin = this.pan = undefined;
    };
    this.canvas.onwheel = (event) => {
      event.preventDefault();
      this.scale = Math.min(
        100,
        Math.max(1, this.scale * Math.exp(-event.deltaY / 600)),
      );
      this.draw();
    };
    this.tools();
  }

  private tools() {
    const modes = [
      "Interior",
      "Exterior",
      "Erase",
      "Exclude",
      "Zone",
      "Connection",
      "Pan",
    ];
    const toolbar = element("tools");
    toolbar.replaceChildren();
    for (const mode of modes) {
      const button = action(mode, () => {
        this.tool = mode;
        this.removeMode = false;
        this.tools();
      });
      button.classList.toggle("primary", mode === this.tool);
      toolbar.append(button);
    }
    const options = element("tool-options");
    options.replaceChildren();

    if (this.tool === "Zone") {
      const zone = this.plan().zones[this.zone] ?? { roof: "Auto", height: 0 };
      options.append(
        integer("Zone number", this.zone, 1, (value) => {
          this.zone = value;
          this.tools();
        }),
        integer("Eaves (0 auto)", zone.height, 0, (height) => {
          this.update((draft) => {
            draft.zones[this.zone] = { ...zone, height };
          });
        }),
        choice("Roof", roofs, zone.roof, (roof) => {
          this.update((draft) => {
            draft.zones[this.zone] = { ...zone, roof };
          });
        }),
        action("Auto split", () => {
          this.update((draft) => {
            draft.zones = {};
            draft.cells.forEach((cell) => {
              cell[2] = 0;
            });
          });
        }),
      );
    }

    if (this.tool === "Connection") {
      const port = this.connection;
      options.append(
        choice(
          "Connection",
          Object.keys(connectionSizes),
          port.kind,
          (kind) => {
            const [width, height] = connectionSizes[kind];
            this.connection = { ...port, kind, width, height };
            this.tools();
          },
        ),
        integer("Width", port.width, 1, (value) => {
          port.width = value;
          this.preview();
        }),
        integer("Height", port.height, 1, (value) => {
          port.height = value;
          this.preview();
        }),
        integer("Sill", port.sill, 0, (value) => {
          port.sill = value;
          this.preview();
        }),
        toggle("Decorative", port.sealed, (value) => {
          port.sealed = value;
        }),
        action("Auto place", () =>
          this.update((draft) => {
            this.pin(draft);
            draft.ports.push({ ...port, at: null });
          }),
        ),
        action(this.removeMode ? "Place opening" : "Remove on map", () => {
          this.removeMode = !this.removeMode;
          this.tools();
        }),
      );
      const names = this.proposals
        .filter((p) => p.io)
        .map((p) => p.io!.name + " (" + p.io!.flow + ")");
      if (names.length) options.append(names.join(" · "));
    }

    if (this.tool === "Exterior") {
      options.append(
        action("Use automatic exterior", () =>
          this.update((draft) => {
            draft.yard = [];
          }),
        ),
      );
    }
    if (this.tool === "Interior") {
      options.append(
        row(
          action("Clear plan", () => {
            this.update((draft) => {
              draft.cells = [];
              draft.ports = [];
              draft.excluded = [];
              draft.yard = [];
              draft.edits = [];
              draft.zones = {};
            });
          }),
        ),
      );
    }
    const instructions: Record<string, string> = {
      Interior:
        "Drag to add a rectangle of usable floor space. Combine rectangles for irregular halls.",
      Exterior:
        "Drag to mark land for detached chimneys. Blue cells replace the automatic exterior. Leave room for walls and an unobstructed shaft.",
      Exclude:
        "Red cells stay clear. An outline marks an open edge where the wall would go.",
      Erase:
        "Drag over cells to remove them from the interior, exterior or exclusion map.",
      Zone: "Drag across existing cells to assign a zone. Use the same number to merge areas.",
      Connection:
        "Click a wall cell just outside the interior to center the opening, or use Auto place.",
      Pan: "Drag to pan. Use the wheel to zoom.",
    };
    element("instructions").textContent = instructions[this.tool];
    this.preview();
  }

  private position(event: PointerEvent): Site {
    return [
      Math.floor(
        (event.offsetX - this.canvas.width / 2) / this.scale + this.center[0],
      ),
      Math.floor(
        (event.offsetY - this.canvas.height / 2) / this.scale + this.center[1],
      ),
    ];
  }

  private pin(draft: Plan) {
    draft.ports.forEach((port, i) => {
      if (!port.at && this.proposals[i]?.at) port.at = this.proposals[i].at;
    });
  }

  private removeAt(site: Site) {
    const index = this.hit.get(site.join());
    if (index === undefined) return;
    this.update((draft) => {
      this.pin(draft);
      draft.ports.splice(index, 1);
    });
  }

  private preview() {
    this.hit.clear();
    this.apertures.forEach((sites, i) =>
      sites.forEach((site) => this.hit.set(site.join(), i)),
    );
    this.candidates.clear();
    const { width, height, sill, kind } = this.connection;
    if (
      this.tool === "Connection" &&
      !this.removeMode &&
      this.plan().layers.openings.enabled
    ) {
      for (const wall of this.walls) {
        if (height + sill >= wall.eave) continue;
        let free = 0;
        for (let i = 0; i < wall.cells.length; i++) {
          const access = wall.access[i];
          const occupied = [i - 1, i, i + 1].some(
            (j) => wall.cells[j] && this.hit.has(wall.cells[j].join()),
          );
          if (
            occupied ||
            !(
              access === "Clear" ||
              (kind === "Pedestrian" && access === "Shared")
            )
          )
            free = 0;
          else if (++free >= width) {
            const start = i - width + 1;
            const key = wall.cells[start + Math.floor(width / 2)].join();
            if (!this.candidates.has(key))
              this.candidates.set(key, { wall, start });
          }
        }
      }
    }
    this.draw();
  }

  private paint(start: Site, end: Site) {
    if (this.tool === "Connection") {
      if (this.removeMode) {
        this.removeAt(end);
        return;
      }
      if (!this.candidates.has(end.join())) return;
      this.update((draft) => {
        this.pin(draft);
        draft.ports.push({ ...this.connection, at: end });
      });
      return;
    }

    this.update((draft) => {
      const source =
        this.tool === "Zone" && this.resolved.length
          ? this.resolved
          : draft.cells;
      const cells = new Map(
        source.map((entry) => [entry.slice(0, 2).join(), entry]),
      );
      const yard = new Map(
        (draft.yard ?? []).map((site) => [site.join(), site]),
      );
      const excluded = new Map(
        draft.excluded.map((site) => [site.join(), site]),
      );
      for (
        let x = Math.min(start[0], end[0]);
        x <= Math.max(start[0], end[0]);
        x++
      ) {
        for (
          let z = Math.min(start[1], end[1]);
          z <= Math.max(start[1], end[1]);
          z++
        ) {
          const key = [x, z].join();
          if (this.tool === "Zone") {
            if (cells.has(key)) cells.set(key, [x, z, this.zone]);
            continue;
          }
          if (this.tool === "Exterior") {
            if (!cells.has(key) && !excluded.has(key)) yard.set(key, [x, z]);
            continue;
          }
          yard.delete(key);
          cells.delete(key);
          excluded.delete(key);
          if (this.tool === "Interior") cells.set(key, [x, z, 0]);
          if (this.tool === "Exclude") excluded.set(key, [x, z]);
        }
      }
      if (["Erase", "Exclude", "Interior"].includes(this.tool)) {
        this.pin(draft);
        const touched = ([x, z]: Site) =>
          x >= Math.min(start[0], end[0]) &&
          x <= Math.max(start[0], end[0]) &&
          z >= Math.min(start[1], end[1]) &&
          z <= Math.max(start[1], end[1]);
        draft.ports = draft.ports.filter((port, i) => {
          const sites = this.apertures[i] ?? (port.at ? [port.at] : []);
          if (!cells.size) return false;
          if (!sites.length) return this.tool === "Interior";
          return sites.every(
            ([x, z]) =>
              !touched([x, z]) &&
              !cells.has([x, z].join()) &&
              [
                [x - 1, z],
                [x + 1, z],
                [x, z - 1],
                [x, z + 1],
              ].some((n) => cells.has(n.join())),
          );
        });
      }
      draft.cells = [...cells.values()];
      draft.excluded = [...excluded.values()];
      draft.yard = [...yard.values()];
    });
  }

  sync(
    zones: Position[] = [],
    proposals: Portal[] = [],
    apertures: Site[][] = [],
    walls: WallRun[] = [],
  ) {
    this.apertures = apertures;
    this.walls = walls;
    this.resolved = zones;
    this.proposals = proposals;
    this.tools();
    this.draw();
  }

  fit() {
    const cells = [...this.plan().cells, ...(this.plan().yard ?? [])];
    if (!cells.length) return;
    let left = Infinity;
    let right = -Infinity;
    let top = Infinity;
    let bottom = -Infinity;
    for (const [x, z] of cells) {
      left = Math.min(left, x);
      top = Math.min(top, z);
      right = Math.max(right, x + 1);
      bottom = Math.max(bottom, z + 1);
    }
    this.center = [(left + right) / 2, (top + bottom) / 2];
    this.scale = Math.min(
      this.canvas.clientWidth / (right - left + 6),
      this.canvas.clientHeight / (bottom - top + 6),
    );
    this.draw();
  }

  private draw() {
    if (!this.canvas.clientWidth) return;
    const canvas = this.canvas;
    canvas.width = canvas.clientWidth;
    canvas.height = canvas.clientHeight;
    const context = this.context;
    const scale = this.scale;
    const left = canvas.width / 2 - this.center[0] * scale;
    const top = canvas.height / 2 - this.center[1] * scale;
    context.translate(left, top);
    context.scale(scale, scale);

    const cells = this.resolved.length ? this.resolved : this.plan().cells;
    context.fillStyle = "#86bcdf";
    for (const [x, z] of this.plan().yard ?? []) context.fillRect(x, z, 1, 1);
    context.fillStyle = "#657774";
    for (const [x, z] of cells) context.fillRect(x - 1, z - 1, 3, 3);
    for (const [x, z, zone] of cells) {
      context.fillStyle = colors[zone % colors.length];
      context.fillRect(x, z, 1, 1);
    }
    context.fillStyle = "#ce6b53";
    for (const [x, z] of this.plan().excluded) context.fillRect(x, z, 1, 1);

    const interior = new Set(cells.map(([x, z]) => `${x},${z}`));
    context.strokeStyle = "#6e1916";
    context.lineWidth = 2 / scale;
    for (const [x, z] of this.plan().excluded) {
      const touchesInterior = [
        [x - 1, z],
        [x + 1, z],
        [x, z - 1],
        [x, z + 1],
      ].some((neighbor) => interior.has(neighbor.join()));
      if (touchesInterior) context.strokeRect(x + 0.1, z + 0.1, 0.8, 0.8);
    }

    if (scale >= 5) {
      context.lineWidth = 1 / scale;
      context.strokeStyle = "#23333125";
      context.beginPath();
      for (
        let x = Math.floor(-left / scale);
        x < (canvas.width - left) / scale;
        x++
      ) {
        context.moveTo(x, -top / scale);
        context.lineTo(x, (canvas.height - top) / scale);
      }
      for (
        let z = Math.floor(-top / scale);
        z < (canvas.height - top) / scale;
        z++
      ) {
        context.moveTo(-left / scale, z);
        context.lineTo((canvas.width - left) / scale, z);
      }
      context.stroke();
    }

    const key = this.cursor?.join() ?? "";
    const hovered = this.hit.get(key);
    if (this.tool === "Connection") {
      const selected =
        hovered === undefined ? undefined : this.proposals[hovered];
      const spec = this.connection;
      element("instructions").textContent = selected
        ? `${selected.io?.name ?? selected.kind} · ${selected.width} wide × ${selected.height} high · ${this.removeMode ? "Click" : "Right-click"} to remove this opening.`
        : this.removeMode
          ? "Click anywhere on a colored opening to remove it."
          : !this.plan().layers.openings.enabled
            ? "Enable Openings first."
            : this.candidates.size
              ? `One click on a green center places one ${spec.kind} opening (${spec.width} wide × ${spec.height} high). Hover to preview. Right-click to remove.`
              : `No free wall for ${spec.kind} (${spec.width} × ${spec.height}). Check headroom, width and spacing.`;
      context.fillStyle = "#20b879";
      for (const center of this.candidates.keys()) {
        const [x, z] = center.split(",").map(Number);
        context.fillRect(x + 0.15, z + 0.15, 0.7, 0.7);
      }
      context.fillStyle = "#9afa9d";
      const candidate = this.candidates.get(key);
      if (candidate)
        for (const [x, z] of candidate.wall.cells.slice(
          candidate.start,
          candidate.start + spec.width,
        ))
          context.fillRect(x, z, 1, 1);
    }
    for (const [i, port] of this.proposals.entries()) {
      if (!port.at) continue;
      const [x, z] = port.at;
      context.fillStyle =
        hovered === i && this.tool === "Connection"
          ? "#e4482c"
          : port.io
            ? port.io.flow === "input"
              ? "#006859"
              : "#aa3f19"
            : "#ffc361";
      for (const [a, b] of this.apertures[i]) context.fillRect(a, b, 1, 1);
      if (!port.io || port.io.side === "Auto") continue;
      const angles = {
        East: 0,
        South: Math.PI / 2,
        West: Math.PI,
        North: -Math.PI / 2,
      };
      const input = port.io.flow === "input";
      context.save();
      context.translate(x + 0.5, z + 0.5);
      context.rotate(angles[port.io.side]);

      if (input) context.rotate(Math.PI);
      context.fillStyle = "white";
      context.beginPath();
      context.moveTo(0.38, 0);
      context.lineTo(-0.28, -0.33);
      context.lineTo(-0.28, 0.33);
      context.fill();
      context.restore();
    }
    if (this.cursor) {
      const [x, z] = this.cursor;
      const [startX, startZ] = this.origin ?? this.cursor;
      const width = Math.abs(x - startX) + 1;
      const depth = Math.abs(z - startZ) + 1;
      context.fillStyle = "#b94b2966";
      if (this.tool !== "Connection")
        context.fillRect(
          Math.min(x, startX),
          Math.min(z, startZ),
          width,
          depth,
        );
      const zone = cells.find(([a, b]) => a === x && b === z)?.[2];
      element("coordinates").textContent =
        `X ${x} · Z ${z} · ${width} × ${depth} · Zone ${zone ?? "—"}`;
    }
  }
}
