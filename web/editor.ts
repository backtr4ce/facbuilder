import { initialPlan, type Plan } from "./model";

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

  change(edit: (draft: Plan) => void, resetAlternatives = false) {
    const draft = structuredClone(this.plan);
    edit(draft);
    if (resetAlternatives) {
      const history = this.history;
      this.project.alternativeIndex = 0;
      this.project.alternatives = [];
      this.histories.clear();
      this.histories.set(0, history);
    }
    this.replace(draft);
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

  previousAlternative() {
    if (this.alternativeIndex > 0) {
      this.visitAlternative(this.alternativeIndex - 1);
    }
  }

  nextAlternative() {
    if (this.alternativeIndex < this.alternativeCount - 1) {
      this.visitAlternative(this.alternativeIndex + 1);
      return;
    }

    this.createAlternative();
  }

  private createAlternative() {
    this.project.alternatives.push(this.plan);
    this.project.alternativeIndex = this.project.alternatives.length;
    const candidate = structuredClone(this.plan);
    for (const settings of Object.values(candidate.layers)) {
      if (!settings.locked && settings.enabled) {
        settings.seed = (settings.seed + 1) >>> 0;
      }
    }
    this.project.plan = candidate;
  }

  private visitAlternative(index: number) {
    const { alternatives } = this.project;
    alternatives.splice(this.alternativeIndex, 0, this.plan);
    const [candidate] = alternatives.splice(index, 1);
    this.project.alternativeIndex = index;
    this.project.plan = candidate;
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
    this.project = project;
    this.histories.clear();
  }
}
