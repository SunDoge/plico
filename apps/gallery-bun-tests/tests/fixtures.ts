import type { Target } from "../generated";

export function target(role: string, label: string): Target {
  return { role, label };
}

export const hz120 = 8_333_333;
