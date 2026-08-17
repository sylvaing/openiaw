import { describe, expect, it } from "vitest";
import { gaugeFraction, needleAngle, polar } from "./gauge";

describe("gauge math", () => {
  it("borne la fraction dans 0..1", () => {
    expect(gaugeFraction(0, 0, 100)).toBe(0);
    expect(gaugeFraction(50, 0, 100)).toBe(0.5);
    expect(gaugeFraction(150, 0, 100)).toBe(1);
    expect(gaugeFraction(-10, 0, 100)).toBe(0);
    expect(gaugeFraction(5, 10, 10)).toBe(0); // plage dégénérée
  });

  it("mappe la plage sur l'arc de 240°", () => {
    expect(needleAngle(0, 0, 100)).toBe(-210);
    expect(needleAngle(100, 0, 100)).toBe(30);
    expect(needleAngle(50, 0, 100)).toBe(-90); // aiguille verticale
  });

  it("calcule les points polaires", () => {
    const p = polar(50, 50, 40, -90);
    expect(p.x).toBeCloseTo(50);
    expect(p.y).toBeCloseTo(10);
  });
});
