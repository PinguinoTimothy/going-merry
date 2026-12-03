import { describe, it, expect } from "vitest";
import { formatBytes } from "./formato";

describe("formatBytes", () => {
  it("formatea cero y bytes sueltos", () => {
    expect(formatBytes(0)).toBe("0 B");
    expect(formatBytes(512)).toBe("512 B");
  });

  it("usa coma decimal y unidades decimales", () => {
    expect(formatBytes(1500)).toBe("1,5 KB");
    expect(formatBytes(1_288_490_188)).toBe("1,3 GB");
  });

  it("no muestra decimales cuando el valor ya es grande", () => {
    expect(formatBytes(856_084_480)).toBe("856 MB");
  });

  it("devuelve un guion ante valores no válidos", () => {
    expect(formatBytes(-1)).toBe("—");
    expect(formatBytes(Number.NaN)).toBe("—");
  });
});
