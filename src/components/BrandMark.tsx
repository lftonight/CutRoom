import React, { useId } from "react";

interface BrandMarkProps {
  size?: number;
  className?: string;
}

/**
 * CutRoom Signature Trademark:
 * Precision anodized cinema camera chassis + multi-coated optical aperture lens
 * sculpted into a bold geometric "C" with silver-white rim light and ruby REC tally dot.
 */
export const BrandMark: React.FC<BrandMarkProps> = ({ size = 22, className }) => {
  const uid = useId().replace(/:/g, "");
  const id = (k: string) => `cr-${uid}-${k}`;

  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 512 512"
      width={size}
      height={size}
      fill="none"
      className={className}
      aria-hidden="true"
      style={{ display: "block", flexShrink: 0 }}
    >
      <defs>
        <linearGradient id={id("body")} x1="60" y1="24" x2="452" y2="488" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#24242B" />
          <stop offset="46%" stopColor="#111116" />
          <stop offset="100%" stopColor="#050507" />
        </linearGradient>
        <linearGradient id={id("bevel")} x1="40" y1="20" x2="472" y2="492" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#FFFFFF" stopOpacity="0.52" />
          <stop offset="35%" stopColor="#D4D4DC" stopOpacity="0.20" />
          <stop offset="100%" stopColor="#FFFFFF" stopOpacity="0.06" />
        </linearGradient>
        <linearGradient id={id("cring")} x1="112" y1="106" x2="394" y2="424" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#FFFFFF" />
          <stop offset="42%" stopColor="#ECECF2" />
          <stop offset="78%" stopColor="#BEBECA" />
          <stop offset="100%" stopColor="#8E8E9E" />
        </linearGradient>
        <linearGradient id={id("focus")} x1="88" y1="96" x2="410" y2="432" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#FFFFFF" stopOpacity="0.56" />
          <stop offset="55%" stopColor="#FFFFFF" stopOpacity="0.20" />
          <stop offset="100%" stopColor="#FFFFFF" stopOpacity="0.05" />
        </linearGradient>
        <radialGradient id={id("glass")} cx="40%" cy="36%" r="64%">
          <stop offset="0%" stopColor="#223556" />
          <stop offset="44%" stopColor="#0D1422" />
          <stop offset="82%" stopColor="#06070B" />
          <stop offset="100%" stopColor="#020204" />
        </radialGradient>
        <radialGradient id={id("ar")} cx="68%" cy="68%" r="44%">
          <stop offset="0%" stopColor="#38BDF8" stopOpacity="0.46" />
          <stop offset="52%" stopColor="#6366F1" stopOpacity="0.16" />
          <stop offset="100%" stopColor="#38BDF8" stopOpacity="0" />
        </radialGradient>
        <linearGradient id={id("glint")} x1="184" y1="196" x2="262" y2="246" gradientUnits="userSpaceOnUse">
          <stop offset="0%" stopColor="#FFFFFF" stopOpacity="0.95" />
          <stop offset="55%" stopColor="#E0F2FE" stopOpacity="0.40" />
          <stop offset="100%" stopColor="#FFFFFF" stopOpacity="0" />
        </linearGradient>
        <radialGradient id={id("rec")} cx="35%" cy="35%" r="65%">
          <stop offset="0%" stopColor="#FF7870" />
          <stop offset="60%" stopColor="#EF4444" />
          <stop offset="100%" stopColor="#B91C1C" />
        </radialGradient>
      </defs>

      <rect x="20" y="20" width="472" height="472" rx="112" fill={`url(#${id("body")})`} stroke={`url(#${id("bevel")})`} strokeWidth="5" />
      <rect x="76" y="64" width="76" height="14" rx="7" fill="#FFFFFF" fillOpacity="0.24" />
      <rect x="164" y="67" width="22" height="8" rx="4" fill="#FFFFFF" fillOpacity="0.12" />

      <circle cx="416" cy="92" r="18" fill="#EF4444" fillOpacity="0.24" />
      <circle cx="416" cy="92" r="11" fill={`url(#${id("rec")})`} />
      <circle cx="412.5" cy="88.5" r="3.2" fill="#FFFFFF" fillOpacity="0.78" />

      <path d="M 385.31 151.57 A 174 174 0 1 0 385.31 384.43" stroke={`url(#${id("focus")})`} strokeWidth="3" strokeLinecap="round" />
      <g stroke="#FFFFFF" strokeOpacity="0.34" strokeWidth="3" strokeLinecap="round">
        <line x1="256" y1="84" x2="256" y2="95" />
        <line x1="256" y1="84" x2="256" y2="95" transform="rotate(-18 256 268)" />
        <line x1="256" y1="84" x2="256" y2="95" transform="rotate(18 256 268)" />
        <line x1="256" y1="84" x2="256" y2="95" transform="rotate(-36 256 268)" />
        <line x1="256" y1="84" x2="256" y2="95" transform="rotate(36 256 268)" />
        <line x1="256" y1="84" x2="256" y2="95" transform="rotate(-90 256 268)" />
      </g>

      <path d="M 356.32 177.67 A 135 135 0 1 0 356.32 358.33" stroke={`url(#${id("cring")})`} strokeWidth="50" strokeLinecap="butt" />
      <path d="M 374.90 160.94 A 160 160 0 1 0 124.94 359.77" stroke="#FFFFFF" strokeOpacity="0.65" strokeWidth="2.5" strokeLinecap="round" />

      <circle cx="256" cy="268" r="98" fill="#040407" stroke="#FFFFFF" strokeOpacity="0.18" strokeWidth="3" />
      <circle cx="256" cy="268" r="88" stroke="#FFFFFF" strokeOpacity="0.08" strokeWidth="2" />
      <circle cx="256" cy="268" r="82" fill={`url(#${id("glass")})`} />
      <circle cx="256" cy="268" r="82" fill={`url(#${id("ar")})`} />

      <circle cx="256" cy="268" r="56" stroke="#FFFFFF" strokeOpacity="0.16" strokeWidth="2" />
      <polygon
        points="256,220 297.6,244 297.6,292 256,316 214.4,292 214.4,244"
        fill="#030408"
        fillOpacity="0.82"
        stroke="#FFFFFF"
        strokeOpacity="0.28"
        strokeWidth="2"
      />
      <circle cx="256" cy="268" r="24" fill="#020306" stroke="#38BDF8" strokeOpacity="0.42" strokeWidth="2.2" />

      <path d="M 192.1 244.7 A 68 68 0 0 1 256.0 200.0" stroke={`url(#${id("glint")})`} strokeWidth="11" strokeLinecap="round" />
      <circle cx="294" cy="304" r="7.5" fill="#38BDF8" fillOpacity="0.62" />
      <circle cx="281" cy="316" r="3.5" fill="#FFFFFF" fillOpacity="0.52" />

      <rect x="374" y="261" width="38" height="14" rx="7" fill="#FFFFFF" fillOpacity="0.26" />
    </svg>
  );
};
