import { action, choice, element, integer, row, toggle } from "./controls";
import type { Plan, Portal, Position, Site } from "./model";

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
  private count = 1;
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
      this.canvas.setPointerCapture(event.pointerId);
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
        }),
        integer("Height", port.height, 1, (value) => {
          port.height = value;
        }),
        integer("Sill", port.sill, 0, (value) => {
          port.sill = value;
        }),
        toggle("Decorative", port.sealed, (value) => {
          port.sealed = value;
        }),
        integer("Quantity", this.count, 1, (value) => {
          this.count = value;
        }),
        action("Auto place", () => {
          this.update((draft) => {
            for (let index = 0; index < this.count; index++) {
              draft.ports.push({ ...port, at: null });
            }
          });
        }),
      );
      this.plan().ports.forEach((request, index) => {
        const resolved = request.io
          ? this.proposals.find((p) => p.io?.name === request.io?.name)
          : undefined;
        const location = (resolved?.at ?? request.at)?.join(", ") ?? "Auto";
        const label = request.io
          ? `${request.io.name} (${request.io.flow} · ${request.kind})`
          : request.kind;
        options.append(
          action(`Remove ${label} · ${location}`, () => {
            this.update((draft) => {
              draft.ports.splice(index, 1);
            });
          }),
        );
      });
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

  private paint(start: Site, end: Site) {
    if (this.tool === "Connection") {
      const [x, z] = end;
      const plan = this.plan();
      const interior = new Set(
        plan.cells.map(([column, row]) => `${column},${row}`),
      );
      const wall =
        !interior.has(end.join()) &&
        !plan.excluded.some(([column, row]) => column === x && row === z) &&
        [
          [x - 1, z],
          [x + 1, z],
          [x, z - 1],
          [x, z + 1],
        ].some((neighbor) => interior.has(neighbor.join()));
      if (!wall) {
        element("instructions").textContent =
          "Choose a wall cell directly outside the interior. Red cells are excluded.";
        return;
      }
      this.update((draft) => {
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
      draft.cells = [...cells.values()];
      draft.excluded = [...excluded.values()];
      draft.yard = [...yard.values()];
    });
  }

  sync(zones: Position[] = [], proposals: Portal[] = []) {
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

    for (const port of this.proposals.length
      ? this.proposals
      : this.plan().ports) {
      if (!port.at) continue;
      const [x, z] = port.at;
      if (!port.io || port.io.side === "Auto") {
        context.fillStyle = "#ffc361";
        context.fillRect(x, z, 1, 1);
        continue;
      }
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
      context.fillStyle = input ? "#006859" : "#aa3f19";
      context.fillRect(-0.5, -Math.floor(port.width / 2) - 0.5, 1, port.width);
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
      context.fillRect(Math.min(x, startX), Math.min(z, startZ), width, depth);
      const zone = cells.find(([a, b]) => a === x && b === z)?.[2];
      element("coordinates").textContent =
        `X ${x} · Z ${z} · ${width} × ${depth} · Zone ${zone ?? "—"}`;
    }
  }
}
