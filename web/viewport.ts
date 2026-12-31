import { configure, createScene } from "block-model-renderer";
import * as THREE from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import type { Block, Position } from "./model";

configure({ THREE, assetsUrl: false });

const pack = fetch("/pack.zip").then((response) => response.arrayBuffer());
type Model = Awaited<ReturnType<typeof createScene>>;

export class Viewport {
  private scene = new THREE.Scene();
  private camera = new THREE.PerspectiveCamera(36, 1, 0.1, 100000);
  private renderer = new THREE.WebGLRenderer({ antialias: true, alpha: true });
  private controls: OrbitControls;
  private current: Model = null;
  private cells = new Map<string, Block>();
  private selection = new THREE.Box3Helper(new THREE.Box3(), 0xffb556);
  private pointerStart = new THREE.Vector2();

  onPick?: (block: Block, adjacent: Position, extend: boolean) => void;

  constructor(private container: HTMLElement) {
    const canvas = this.renderer.domElement;
    container.append(canvas);
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio, 2));
    this.controls = new OrbitControls(this.camera, canvas);
    this.controls.addEventListener("change", () => this.paint());
    this.selection.visible = false;
    this.scene.add(this.selection);
    new ResizeObserver(() => this.resize()).observe(container);

    canvas.addEventListener("pointerdown", (event) => {
      this.pointerStart.set(event.clientX, event.clientY);
    });
    canvas.addEventListener("click", (event) => this.pick(event));
  }

  private resize() {
    const { clientWidth, clientHeight } = this.container;
    if (!clientWidth || !clientHeight) return;
    this.renderer.setSize(clientWidth, clientHeight);
    this.camera.aspect = clientWidth / clientHeight;
    this.camera.updateProjectionMatrix();
    this.paint();
  }

  private paint() {
    this.renderer.render(this.scene, this.camera);
  }

  fit() {
    if (!this.current) return;
    const bounds = new THREE.Box3().setFromObject(this.current.group);
    const center = bounds.getCenter(new THREE.Vector3());
    const radius = bounds.getSize(new THREE.Vector3()).length() / 2;
    const angle = THREE.MathUtils.degToRad(this.camera.fov / 2);
    const distance =
      (radius * 0.88) / (Math.sin(angle) * Math.min(1, this.camera.aspect));
    const direction = new THREE.Vector3(0.85, 0.76, 1.3).normalize();
    this.controls.target.copy(center);
    this.camera.position.copy(center).addScaledVector(direction, distance);
    this.camera.far = Math.max(10000, distance * 10);
    this.camera.updateProjectionMatrix();
    this.controls.update();
    this.paint();
  }

  async show(
    blocks: Block[],
    signal: AbortSignal,
    progress: (message: string) => void,
    fit: boolean,
  ) {
    const assets = await pack;
    signal.throwIfAborted();
    const model = blocks.length
      ? await createScene(assets, blocks, {
          version: "1.21.1",
          lighting: "world",
          shouldCancel: () => signal.aborted,
          onProgress(stage, done, total) {
            progress(`${stage.name} · ${done} / ${total}`);
          },
        })
      : null;
    if (signal.aborted) {
      model?.dispose();
      signal.throwIfAborted();
    }

    this.current?.dispose();
    this.current = model;
    this.cells = new Map(blocks.map((block) => [block.pos.join(), block]));
    this.selection.visible = false;
    if (model) this.scene.add(model.group);
    if (fit) this.fit();
    this.paint();
  }

  clearHighlight() {
    this.selection.visible = false;
    this.paint();
  }

  highlight(first: Position, last = first) {
    const box = this.selection.box;
    const start = new THREE.Vector3(...first).multiplyScalar(16);
    const end = new THREE.Vector3(...last).multiplyScalar(16);
    box.setFromPoints([start, end]).expandByScalar(8.2);
    this.selection.visible = true;
    this.paint();
  }

  private pick(event: MouseEvent) {
    if (!this.current) return;
    const point = new THREE.Vector2(event.clientX, event.clientY);
    if (point.distanceTo(this.pointerStart) > 4) return;

    const area = this.renderer.domElement.getBoundingClientRect();
    point.x = ((point.x - area.left) / area.width) * 2 - 1;
    point.y = 1 - ((point.y - area.top) / area.height) * 2;
    const ray = new THREE.Raycaster();
    ray.setFromCamera(point, this.camera);
    const hit = ray.intersectObject(this.current.group, true)[0];
    if (!hit?.face) return;

    const normal = hit.face.normal
      .clone()
      .transformDirection(hit.object.matrixWorld);
    const position = hit.point
      .clone()
      .addScaledVector(normal, -0.1)
      .divideScalar(16)
      .round();
    const block = this.cells.get(position.toArray().join());
    if (!block) return;
    const adjacent = position.add(normal.round()).toArray() as Position;
    this.onPick?.(block, adjacent, event.shiftKey);
  }
}
