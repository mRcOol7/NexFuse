import { cn } from "@/utils/cn";

export type NexFuseLogoVariant = "color" | "light" | "dark" | "mono";

export interface NexFuseLogoProps {
  variant?: NexFuseLogoVariant;
  size?: number;
  className?: string;
}

/**
 * Original scalable NexFuse brand mark: three independent network paths
 * converging smoothly into a single high-throughput stream.
 */
export function NexFuseLogo({
  variant = "color",
  size = 28,
  className,
}: NexFuseLogoProps) {
  const isMono = variant === "mono";
  const isLightSurface = variant === "light";

  const bgFill = isMono
    ? "none"
    : isLightSurface
      ? "#ffffff"
      : "#0c1b33";
  const bgStroke = isMono ? "currentColor" : isLightSurface ? "#d5dde7" : "none";
  const c1 = isMono ? "currentColor" : isLightSurface ? "#0891b2" : "#22d3ee";
  const c2 = isMono ? "currentColor" : isLightSurface ? "#0b63e5" : "#3b82f6";
  const c3 = isMono ? "currentColor" : isLightSurface ? "#2563eb" : "#60a5fa";
  const arrow = isMono ? "currentColor" : isLightSurface ? "#0c1b33" : "#ecf2f9";

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 64 64"
      width={size}
      height={size}
      className={cn("shrink-0", className)}
      role="img"
      aria-label="NexFuse"
    >
      <rect
        x="2"
        y="2"
        width="60"
        height="60"
        rx="14"
        fill={bgFill}
        stroke={bgStroke}
        strokeWidth={isMono ? 3 : isLightSurface ? 2 : 0}
      />
      <path
        d="M16 20 C24 20, 26 32, 34 32 L48 32"
        fill="none"
        stroke={c1}
        strokeWidth="4.5"
        strokeLinecap="round"
      />
      <path
        d="M16 32 L48 32"
        fill="none"
        stroke={c2}
        strokeWidth="4.5"
        strokeLinecap="round"
      />
      <path
        d="M16 44 C24 44, 26 32, 34 32 L48 32"
        fill="none"
        stroke={c3}
        strokeWidth="4.5"
        strokeLinecap="round"
      />
      <path
        d="M41 25 L48 32 L41 39"
        fill="none"
        stroke={arrow}
        strokeWidth="4.5"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      {!isMono ? (
        <>
          <circle cx="16" cy="20" r="3" fill={c1} />
          <circle cx="16" cy="32" r="3" fill={c2} />
          <circle cx="16" cy="44" r="3" fill={c3} />
        </>
      ) : null}
    </svg>
  );
}
