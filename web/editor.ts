import { initialPlan, type Plan } from "./model";

export interface Project {
  plan: Plan;
  alternatives: Plan[];
}

export class Editor {
  private previous: Plan[] = [];
  private following: Plan[] = [];
  project: Project = { plan: initialPlan(), alternatives: [] };

  get plan() {
    return this.project.plan;
  }

  get canUndo() {
    return this.previous.length > 0;
  }

  get canRedo() {
    return this.following.length > 0;
  }

  change(edit: (draft: Plan) => void) {
    const draft = structuredClone(this.plan);
    edit(draft);
    this.replace(draft);
  }

  replace(plan: Plan) {
    this.previous.push(this.plan);
    this.following = [];
    this.project.plan = plan;
  }

  undo() {
    const target = this.previous.pop();
    if (target) {
      this.following.push(this.plan);
      this.project.plan = target;
    }
  }

  redo() {
    const target = this.following.pop();
    if (target) {
      this.previous.push(this.plan);
      this.project.plan = target;
    }
  }

  alternative() {
    this.project.alternatives.push(this.plan);
    this.change((draft) => {
      for (const settings of Object.values(draft.layers)) {
        if (!settings.locked && settings.enabled) {
          settings.seed = (settings.seed + 1) >>> 0;
        }
      }
    });
  }

  compare(index: number) {
    const candidate = this.project.alternatives[index];
    this.project.alternatives[index] = this.plan;
    this.replace(candidate);
  }

  open(project: Project) {
    if (!Array.isArray(project.alternatives) || !project.plan?.layers) {
      throw new Error("Choose an editable Foundry JSON file.");
    }
    this.project = project;
    this.previous = [];
    this.following = [];
  }
}
