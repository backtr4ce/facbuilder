import { profiles, initialPlan, type Plan } from "./model";

export interface Project {
  plan: Plan;
  alternatives: Plan[];
  alternativeIndex?: number;
}

interface History {
  previous: Plan[];
  following: Plan[];
}

export class Editor {
  private histories = new Map<number, History>();

  private get history() {
    const index = this.alternativeIndex;
    let history = this.histories.get(index);
    if (!history) {
      history = { previous: [], following: [] };
      this.histories.set(index, history);
    }
    return history;
  }

  project: Project = { plan: initialPlan(), alternatives: [] };

  get plan() {
    return this.project.plan;
  }

  get canUndo() {
    return this.history.previous.length > 0;
  }

  get canRedo() {
    return this.history.following.length > 0;
  }

  change(edit: (draft: Plan) => void) {
    const draft = structuredClone(this.plan);
    edit(draft);
    this.replace(draft);
  }

  acceptConfiguration(plan: Plan) {
    const history = this.history;
    this.project.alternativeIndex = 0;
    this.project.alternatives = [];
    this.histories.clear();
    this.histories.set(0, history);
    this.replace(plan);
  }

  replace(plan: Plan) {
    this.history.previous.push(this.plan);
    this.history.following = [];
    this.project.plan = plan;
  }

  undo() {
    const target = this.history.previous.pop();
    if (target) {
      this.history.following.push(this.plan);
      this.project.plan = target;
    }
  }

  redo() {
    const target = this.history.following.pop();
    if (target) {
      this.history.previous.push(this.plan);
      this.project.plan = target;
    }
  }

  get alternativeIndex() {
    return this.project.alternativeIndex ?? this.project.alternatives.length;
  }

  get alternativeCount() {
    return this.project.alternatives.length + 1;
  }

  // Prepare navigation without committing a failed or cancelled generation.
  alternative(direction: -1 | 1) {
    const index = this.alternativeIndex + direction;
    if (index < 0) return;
    const alternatives = [...this.project.alternatives];
    alternatives.splice(this.alternativeIndex, 0, this.plan);
    const plan = alternatives.splice(index, 1)[0] ?? advance(this.plan);
    return { plan, alternatives, alternativeIndex: index };
  }

  open(project: Project) {
    if (!Array.isArray(project.alternatives) || !project.plan?.layers) {
      throw new Error("Choose an editable Foundry JSON file.");
    }
    const index = project.alternativeIndex ?? project.alternatives.length;
    if (
      !Number.isInteger(index) ||
      index < 0 ||
      index > project.alternatives.length
    ) {
      throw new Error("The saved alternative number is invalid.");
    }
    for (const plan of [project.plan, ...project.alternatives]) {
      if (typeof plan.profile === "string") {
        const profile = profiles[plan.profile];
        if (!profile) throw new Error("Unknown saved profile");
        plan.profile = structuredClone(profile);
      }
    }
    this.project = project;
    this.histories.clear();
  }
}

// Conjugate a full-period 32-bit recurrence by a reversible bit shuffle.
// An odd increment and a multiplier congruent to 1 mod 4 visit every seed.
export function nextSeed(layer: string, seed: number) {
  let stream = 2166136261;
  for (const character of layer)
    stream = Math.imul(stream ^ character.charCodeAt(0), 16777619);
  const state = seed ^ (seed >>> 16);
  const next = (Math.imul(state, 1664525) + (stream | 1)) >>> 0;
  return (next ^ (next >>> 16)) >>> 0;
}

function advance(current: Plan) {
  const plan = structuredClone(current);
  if (!plan.layers.shell.locked && !plan.locked_blocks?.shell) {
    plan.palette_seed = ((plan.palette_seed ?? 0) + 1) >>> 0;
  }
  for (const [key, settings] of Object.entries(plan.layers)) {
    if (!settings.locked && !plan.locked_blocks?.[key])
      settings.seed = nextSeed(key, settings.seed);
  }
  return plan;
}
