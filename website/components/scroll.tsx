'use client';

// Our own scrollbar over real native scrolling: the bar only reads the position and, when
// dragged or clicked, sets it. Wheel, touch, keys and find in page stay the browser's.
import { useEffect, useRef, type ComponentProps, type PointerEvent, type RefObject } from 'react';

type Axis = 'x' | 'y';

// What a bar moves. `content` is the size to scroll through; the page has no frame of its own.
type Parts = { scroller: Element; content: HTMLElement; frame: 'area' | 'page' };

const HIT = 24;
const MIN_THUMB = 24;
const LINGER_MS = 900;

function measure({ scroller, content, frame }: Parts, axis: Axis) {
  const vertical = axis === 'y';
  const view = vertical ? scroller.clientHeight : scroller.clientWidth;
  // The bar sits inside an area, so its scrollHeight would count the bar itself.
  const size = frame === 'page' ? scroller : content;
  const total = frame === 'page' ? (vertical ? size.scrollHeight : size.scrollWidth) : vertical ? content.offsetHeight : content.offsetWidth;
  return { view, total, position: vertical ? scroller.scrollTop : scroller.scrollLeft };
}

function Bar({ axis, parts }: { axis: Axis; parts: () => Parts | null }) {
  const bar = useRef<HTMLDivElement>(null);
  const track = useRef<HTMLDivElement>(null);
  const thumb = useRef<HTMLDivElement>(null);
  const drag = useRef<{ pointer: number; position: number; ratio: number }>(null);

  useEffect(() => {
    // `parts` only reads refs and the document, so the first one serves for good.
    const found = parts();
    const element = bar.current;
    const rail = track.current;
    const knob = thumb.current;
    if (!found || !element || !rail || !knob) return;
    const vertical = axis === 'y';
    let linger = 0;

    // On touch the bar only shows while something is happening.
    function wake() {
      window.clearTimeout(linger);
      element!.dataset.active = '';
      linger = window.setTimeout(() => delete element!.dataset.active, LINGER_MS);
    }

    function update() {
      const { view, total, position } = measure(found!, axis);
      const hidden = total - view <= 1;
      if (element!.hidden && !hidden) wake();
      element!.hidden = hidden;
      if (hidden) return;
      if (found!.frame === 'area') {
        // The rail is a point in the top left corner: the bar is placed along the far edge from there.
        element!.style[vertical ? 'height' : 'width'] = `${view}px`;
        if (vertical) element!.style.left = `${found!.scroller.clientWidth - HIT}px`;
        else element!.style.top = `${found!.scroller.clientHeight - HIT}px`;
      }
      const length = vertical ? rail!.clientHeight : rail!.clientWidth;
      const size = Math.min(length, Math.max(MIN_THUMB, (length * view) / total));
      const at = (length - size) * Math.min(1, position / (total - view));
      knob!.style[vertical ? 'height' : 'width'] = `${size}px`;
      knob!.style.transform = vertical ? `translateY(${at}px)` : `translateX(${at}px)`;
    }

    const onScroll = () => {
      update();
      wake();
    };
    const events: EventTarget = found.frame === 'page' ? window : found.scroller;
    events.addEventListener('scroll', onScroll, { passive: true });
    window.addEventListener('resize', update);
    // Observing also gives the first measurement.
    const sizes = new ResizeObserver(update);
    sizes.observe(found.scroller);
    sizes.observe(found.content);

    return () => {
      window.clearTimeout(linger);
      events.removeEventListener('scroll', onScroll);
      window.removeEventListener('resize', update);
      sizes.disconnect();
    };
  }, [axis]);

  function onPointerDown(event: PointerEvent<HTMLDivElement>) {
    const found = parts();
    if (event.button !== 0 || !found || !track.current || !thumb.current) return;
    // Keeps focus where it is (the prompt, with its menu) and selects no text.
    event.preventDefault();
    const vertical = axis === 'y';
    const pointer = vertical ? event.clientY : event.clientX;
    const box = thumb.current.getBoundingClientRect();
    const [start, end] = vertical ? [box.top, box.bottom] : [box.left, box.right];
    const { view, total, position } = measure(found, axis);

    if (pointer >= start && pointer <= end) {
      const free = (vertical ? track.current.clientHeight : track.current.clientWidth) - (end - start);
      event.currentTarget.setPointerCapture(event.pointerId);
      event.currentTarget.dataset.drag = '';
      drag.current = { pointer, position, ratio: free > 0 ? (total - view) / free : 0 };
    } else {
      // A click on the track moves one page towards it.
      const step = (pointer < start ? -1 : 1) * view * 0.9;
      const smooth = !window.matchMedia('(prefers-reduced-motion: reduce)').matches;
      found.scroller.scrollBy({ [vertical ? 'top' : 'left']: step, behavior: smooth ? 'smooth' : 'auto' });
    }
  }

  function onPointerMove(event: PointerEvent<HTMLDivElement>) {
    const found = parts();
    const held = drag.current;
    if (!found || !held) return;
    const moved = (axis === 'y' ? event.clientY : event.clientX) - held.pointer;
    found.scroller[axis === 'y' ? 'scrollTop' : 'scrollLeft'] = held.position + moved * held.ratio;
  }

  function release(event: PointerEvent<HTMLDivElement>) {
    drag.current = null;
    delete event.currentTarget.dataset.drag;
  }

  return (
    <div
      ref={bar}
      className={`sb sb-${axis}`}
      aria-hidden="true"
      hidden
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onLostPointerCapture={release}
    >
      <div ref={track} className="sb-track">
        <div ref={thumb} className="sb-thumb" />
      </div>
    </div>
  );
}

// A scrolling box with our bar. The props and ref go to the element that scrolls.
export function ScrollArea({
  axis = 'y',
  className,
  contentClassName,
  children,
  ref,
  ...props
}: Omit<ComponentProps<'div'>, 'ref'> & {
  axis?: Axis;
  contentClassName?: string;
  ref?: RefObject<HTMLElement | null>;
}) {
  const scroller = useRef<HTMLDivElement>(null);
  const content = useRef<HTMLDivElement>(null);
  const parts = (): Parts | null =>
    scroller.current && content.current ? { scroller: scroller.current, content: content.current, frame: 'area' } : null;

  return (
    <div
      {...props}
      className={`scroll scroll-${axis} ${className ?? ''}`}
      ref={(element) => {
        scroller.current = element;
        if (ref) ref.current = element;
      }}
    >
      {/* Zero-sized and stuck to the corner: wheel and touch over the bar still scroll the box. */}
      <div className="sb-rail">
        <Bar axis={axis} parts={parts} />
      </div>
      <div ref={content} className={`scroll-content ${contentClassName ?? ''}`}>
        {children}
      </div>
    </div>
  );
}

// The same bar for the page itself.
export function PageScrollbar() {
  return (
    <div className="sb-page">
      <Bar
        axis="y"
        parts={() => {
          const scroller = document.scrollingElement;
          return scroller && { scroller, content: document.body, frame: 'page' };
        }}
      />
    </div>
  );
}
