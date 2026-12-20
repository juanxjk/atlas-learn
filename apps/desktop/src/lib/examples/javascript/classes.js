class Shape {
  static count = 0;
  static #registry = [];
  static { Shape.kind = "shape"; }
  static register(s) { Shape.#registry.push(s.name); return Shape.#registry.length; }

  #id;
  name = "unnamed";

  constructor(name) {
    if (new.target === Shape) throw new TypeError("Shape is abstract");
    this.name = name;
    this.#id = ++Shape.count;
    Shape.register(this);
  }
  get id() { return this.#id; }
  area() { throw new Error("not implemented"); }
  #secret() { return "secret of " + this.name; }
  reveal() { return this.#secret(); }
  static isShape(o) { return #id in o; }
  describe() { return `${this.name} #${this.id} area ${this.area().toFixed(2)}`; }
  get [Symbol.toStringTag]() { return "Shape"; }
}

class Circle extends Shape {
  constructor(r) { super("circle"); this.r = r; }
  area() { return Math.PI * this.r ** 2; }
  describe() { return super.describe() + " (round)"; }
  set radius(v) { if (v < 0) throw new RangeError("negative"); this.r = v; }
  get radius() { return this.r; }
}
class Square extends Shape {
  constructor(side) { super("square"); this.side = side; }
  area() { return this.side ** 2; }
}

const c = new Circle(1);
const s = new Square(3);
console.log(c.describe());
console.log(s.describe());
console.log(c.reveal(), c.radius);
c.radius = 2;
console.log(c.r, Shape.count, Shape.kind);
try { c.radius = -1; } catch (e) { console.log(e.name, e.message); }
try { new Shape("x"); } catch (e) { console.log(e.message); }
console.log(Shape.isShape(c), Shape.isShape({}), c.id, s.id);
console.log(c instanceof Circle, c instanceof Shape, s instanceof Circle);
console.log(Object.prototype.toString.call(c), String(c));
console.log(typeof Shape, Object.getPrototypeOf(Circle) === Shape, c.constructor.name);
console.log(Object.keys(c).join(), JSON.stringify(c));
try { Circle(); } catch (e) { console.log(e.name); }

// A class expression and a mixin.
const Named = (Base) => class extends Base { label() { return "<" + this.name + ">"; } };
class Tagged extends Named(Square) {}
console.log(new Tagged(2).label(), Shape.count);
