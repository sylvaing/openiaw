import { describe, expect, it } from "vitest";
import { RingBuffer } from "./ring";

describe("RingBuffer", () => {
  it("restitue les points dans l'ordre d'insertion", () => {
    const rb = new RingBuffer(4);
    rb.push(1, 10);
    rb.push(2, 20);
    const [t, v] = rb.toArrays();
    expect(t).toEqual([1, 2]);
    expect(v).toEqual([10, 20]);
  });

  it("écrase les plus anciens une fois plein", () => {
    const rb = new RingBuffer(3);
    for (let i = 1; i <= 5; i++) rb.push(i, i * 10);
    const [t, v] = rb.toArrays();
    expect(t).toEqual([3, 4, 5]);
    expect(v).toEqual([30, 40, 50]);
    expect(rb.length).toBe(3);
  });

  it("clear vide le tampon", () => {
    const rb = new RingBuffer(2);
    rb.push(1, 1);
    rb.clear();
    expect(rb.length).toBe(0);
    expect(rb.toArrays()).toEqual([[], []]);
  });
});
