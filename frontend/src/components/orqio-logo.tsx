import React from "react";
import { cn } from "@/lib/utils";

type LogoVariant = "auto" | "light" | "dark" | "mono" | "accent";

interface OrqioMarkProps extends React.SVGProps<SVGSVGElement> {
  variant?: LogoVariant;
}

interface OrqioLogoProps extends React.SVGProps<SVGSVGElement> {
  variant?: Exclude<LogoVariant, "accent">;
}

function getFillClasses(variant: LogoVariant): {
  primary: string;
  accent: string;
} {
  switch (variant) {
    case "light":
      return { primary: "fill-[#0B0B0D]", accent: "fill-[#E85D2B]" };
    case "dark":
      return { primary: "fill-[#F8F7F4]", accent: "fill-[#E85D2B]" };
    case "mono":
      return { primary: "fill-current", accent: "fill-current" };
    case "accent":
      return { primary: "fill-[#E85D2B]", accent: "fill-[#E85D2B]" };
    case "auto":
    default:
      return {
        primary: "fill-[#0B0B0D] dark:fill-[#F8F7F4]",
        accent: "fill-[#E85D2B]",
      };
  }
}

export function OrqioMark({
  variant = "auto",
  className,
  ...props
}: OrqioMarkProps) {
  const { primary, accent } = getFillClasses(variant);

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 128 128"
      fill="none"
      role="img"
      aria-label="Orqio"
      className={cn("shrink-0", className)}
      {...props}
    >
      <path
        d="M 119.98 64.47 L 95.79 64.47 A 31.82 31.82 0 1 0 39.87 86.55 L 55.36 71.06 Q 58.40 68.02 62.70 68.02 L 83.84 68.02 Q 85.60 68.02 84.36 69.27 L 39.67 113.95 Q 38.15 115.48 36.26 114.45 A 56.00 56.00 0 1 1 119.98 64.47 Z"
        className={primary}
      />
      <path
        d="M 119.70 71.58 L 103.59 71.58 Q 99.29 71.58 96.25 74.62 L 65.05 105.82 Q 63.11 107.76 63.11 110.49 L 63.11 115.90 Q 63.11 118.24 65.46 118.24 L 79.33 118.24 Q 83.64 118.24 87.60 116.58 A 56.00 56.00 0 0 0 119.70 71.58 Z"
        className={accent}
      />
    </svg>
  );
}

export function OrqioLogo({
  variant = "auto",
  className,
  ...props
}: OrqioLogoProps) {
  const { primary, accent } = getFillClasses(variant);

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 456 128"
      fill="none"
      role="img"
      aria-label="Orqio"
      className={cn("shrink-0", className)}
      {...props}
    >
      <path
        d="M 115.98 61.17 L 91.79 61.17 A 31.82 31.82 0 1 0 35.87 83.25 L 51.36 67.76 Q 54.40 64.72 58.70 64.72 L 79.84 64.72 Q 81.60 64.72 80.36 65.97 L 35.67 110.65 Q 34.15 112.18 32.26 111.15 A 56.00 56.00 0 1 1 115.98 61.17 Z"
        className={primary}
      />
      <path
        d="M 115.70 68.28 L 99.59 68.28 Q 95.29 68.28 92.25 71.32 L 61.05 102.52 Q 59.11 104.46 59.11 107.19 L 59.11 112.60 Q 59.11 114.94 61.46 114.94 L 75.33 114.94 Q 79.64 114.94 83.60 113.28 A 56.00 56.00 0 0 0 115.70 68.28 Z"
        className={accent}
      />
      <g transform="translate(145.00, 5.00)">
        <path
          d="M 0.70 57.00 A 36.80 35.00 0 1 0 74.30 57.00 A 36.80 35.00 0 1 0 0.70 57.00 Z M 15.20 57.00 A 22.30 20.50 0 1 1 59.80 57.00 A 22.30 20.50 0 1 1 15.20 57.00 Z"
          fillRule="evenodd"
          className={primary}
        />
        <path
          d="M 83.00 91.50 L 83.00 50.00 C 83.00 33.00 93.80 22.50 110.00 22.50 L 121.50 22.50 L 121.50 37.00 L 110.00 37.00 C 101.50 37.00 97.50 41.20 97.50 50.00 L 97.50 91.50 Z"
          className={primary}
        />
        <path
          d="M 123.70 57.00 A 35.80 35.00 0 1 0 195.30 57.00 A 35.80 35.00 0 1 0 123.70 57.00 Z M 138.20 57.00 A 21.30 20.50 0 1 1 180.80 57.00 A 21.30 20.50 0 1 1 138.20 57.00 Z"
          fillRule="evenodd"
          className={primary}
        />
        <rect x="181.00" y="23.00" width="14.50" height="93.00" className={primary} />
        <rect x="206.00" y="24.00" width="14.50" height="67.50" className={primary} />
        <rect x="206.00" y="0.00" width="14.50" height="14.50" rx="1.6" className={accent} />
        <path
          d="M 229.00 57.00 A 36.00 35.00 0 1 0 301.00 57.00 A 36.00 35.00 0 1 0 229.00 57.00 Z M 243.50 57.00 A 21.50 20.50 0 1 1 286.50 57.00 A 21.50 20.50 0 1 1 243.50 57.00 Z"
          fillRule="evenodd"
          className={primary}
        />
      </g>
    </svg>
  );
}
