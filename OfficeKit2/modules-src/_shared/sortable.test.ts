import { describe, expect, it } from "vitest";
import { moveItem } from "./sortable";
describe("moveItem", () => {
  it("moves forward and back without mutating", () => {
    const a = [1, 2, 3, 4];
    expect(moveItem(a, 0, 2)).toEqual([2, 3, 1, 4]);
    expect(moveItem(a, 3, 1)).toEqual([1, 4, 2, 3]);
    expect(a).toEqual([1, 2, 3, 4]);
  });
});
