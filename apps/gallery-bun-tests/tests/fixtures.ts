import type { Target } from "../generated";

export function target(role: string, label: string): Target {
  return { role, label };
}

export const hz120 = 8_333_333;

export const button = (label: string) => target("button", label);
export const radio = (label: string) => target("radio", label);
