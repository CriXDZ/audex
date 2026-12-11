import { motion } from "motion/react";
import { useEffect, useRef, useState } from "react";
import { PiMusicNoteFill } from "react-icons/pi";
import { SPRING_STAGE } from "../../lib/motion";

interface LazyCoverProps {
  trackId: string;
  cachedSrc: string | null | undefined;
  eager?: boolean;
  requestCover: (trackId: string) => Promise<string | null>;
}

export function LazyCover({
  trackId,
  cachedSrc,
  eager = false,
  requestCover
}: LazyCoverProps) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const [failedSrc, setFailedSrc] = useState<string | null>(null);

  useEffect(() => {
    if (cachedSrc !== undefined) return;

    if (eager) {
      void requestCover(trackId);
      return;
    }

    const node = containerRef.current;
    if (!node || typeof IntersectionObserver === "undefined") {
      void requestCover(trackId);
      return;
    }

    const observer = new IntersectionObserver(
      (entries) => {
        for (const entry of entries) {
          if (!entry.isIntersecting) continue;
          observer.unobserve(node);
          void requestCover(trackId);
        }
      },
      { rootMargin: "160px 0px", threshold: 0 }
    );

    observer.observe(node);
    return () => observer.disconnect();
  }, [cachedSrc, eager, requestCover, trackId]);

  const showImage = Boolean(cachedSrc) && failedSrc !== cachedSrc;

  return (
    <div
      ref={containerRef}
      style={{ boxShadow: "var(--shadow-card)" }}
      className="relative flex h-10 w-10 shrink-0 items-center justify-center overflow-hidden rounded-lg border border-[var(--border-hairline)] bg-[var(--surface-card)] text-[var(--text-tertiary)]"
    >
      <PiMusicNoteFill className="h-[18px] w-[18px]" aria-hidden="true" />
      {showImage && cachedSrc && (
        <motion.img
          key={cachedSrc}
          src={cachedSrc}
          alt=""
          data-testid="download-row-cover"
          initial={{ opacity: 0, scale: 0.96 }}
          animate={{ opacity: 1, scale: 1 }}
          transition={SPRING_STAGE}
          onError={() => setFailedSrc(cachedSrc)}
          className="absolute inset-0 block h-full w-full object-cover"
        />
      )}
    </div>
  );
}
