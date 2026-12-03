import { useEffect, useState } from "react";

/** Frames per second of the webview, sampled twice a second. */
export function useFps() {
  const [fps, setFps] = useState(0);

  useEffect(() => {
    let frames = 0;
    let last = performance.now();
    let handle = 0;
    const loop = (time: number) => {
      frames += 1;
      if (time - last >= 500) {
        setFps(Math.round((frames * 1000) / (time - last)));
        frames = 0;
        last = time;
      }
      handle = requestAnimationFrame(loop);
    };
    handle = requestAnimationFrame(loop);
    return () => cancelAnimationFrame(handle);
  }, []);

  return fps;
}
