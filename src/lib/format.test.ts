import { describe, expect, it } from "vitest";
import { formatValue, unitKey } from "./format";
import type { CatalogParam } from "./api";

const rpm: CatalogParam = {
  id: "PERIODE",
  unit: "rpm",
  decimals: 0,
  requests: [1, 2],
  graphable: true,
};

const batt: CatalogParam = {
  id: "V_BATT",
  unit: "volt",
  decimals: 2,
  requests: [10],
  graphable: true,
};

const flag: CatalogParam = {
  id: "StaEngRun",
  unit: "bool",
  decimals: 0,
  requests: [0x13],
  graphable: false,
};

describe("formatValue", () => {
  it("respecte les décimales du catalogue", () => {
    expect(formatValue(rpm, 904.4)).toBe("904");
    expect(formatValue(batt, 14)).toBe("14.00");
  });

  it("rend les bits d'état en yes/no", () => {
    expect(formatValue(flag, 1)).toBe("yes");
    expect(formatValue(flag, 0)).toBe("no");
  });

  it("construit la clé d'unité", () => {
    expect(unitKey(rpm)).toBe("unit.rpm");
  });
});
