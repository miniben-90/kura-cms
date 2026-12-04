/** Licenses: `all` (all rights reserved) or `x,y` Creative Commons style (x: commercial use y/n; y: modifications y/s/n). */
export interface LicenseOption {
  value: string;
  label: string;
  short: string;
}

export const LICENSES: LicenseOption[] = [
  { value: "all", label: "All rights reserved", short: "©" },
  { value: "y,y", label: "CC BY — attribution", short: "CC BY" },
  { value: "y,s", label: "CC BY-SA — share alike", short: "CC BY-SA" },
  { value: "y,n", label: "CC BY-ND — no derivatives", short: "CC BY-ND" },
  { value: "n,y", label: "CC BY-NC — non-commercial", short: "CC BY-NC" },
  { value: "n,s", label: "CC BY-NC-SA — non-commercial, share alike", short: "CC BY-NC-SA" },
  { value: "n,n", label: "CC BY-NC-ND — non-commercial, no derivatives", short: "CC BY-NC-ND" },
];

export function licenseLabel(value: string): string {
  return LICENSES.find((l) => l.value === value)?.label ?? value;
}

export function licenseShort(value: string): string {
  return LICENSES.find((l) => l.value === value)?.short ?? value;
}
