import { useRef, useCallback } from 'react';

interface DragHandleProps {
  onDelta: (dx: number) => void;
  onCollapse: () => void;
  side: 'left' | 'right';
}

export default function DragHandle({ onDelta, onCollapse, side }: DragHandleProps) {
  const dragging = useRef(false);
  const lastX = useRef(0);

  const onMouseDown = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    dragging.current = true;
    lastX.current = e.clientX;
    document.body.style.cursor = 'col-resize';
    document.body.style.userSelect = 'none';

    const onMove = (ev: MouseEvent) => {
      if (!dragging.current) return;
      const dx = ev.clientX - lastX.current;
      lastX.current = ev.clientX;
      onDelta(side === 'left' ? dx : -dx);
    };
    const onUp = () => {
      dragging.current = false;
      document.body.style.cursor = '';
      document.body.style.userSelect = '';
      window.removeEventListener('mousemove', onMove);
      window.removeEventListener('mouseup', onUp);
    };
    window.addEventListener('mousemove', onMove);
    window.addEventListener('mouseup', onUp);
  }, [onDelta, side]);

  const onDoubleClick = useCallback((e: React.MouseEvent) => {
    e.preventDefault();
    // Reset to default handled by parent via a delta of "reset" — but simpler:
    // just call with a large delta in the snap direction; parent clamps.
    onDelta(side === 'left' ? 9999 : -9999);
  }, [onDelta, side]);

  return (
    <div
      className="drag-handle"
      onMouseDown={onMouseDown}
      onDoubleClick={onDoubleClick}
      title={side === 'left' ? 'Drag to resize sidebar' : 'Drag to resize panel'}
    >
      <div className="drag-handle-grip" />
      <button
        className="drag-handle-collapse"
        onClick={(e) => { e.stopPropagation(); onCollapse(); }}
        title={side === 'left' ? 'Hide sidebar ([)' : 'Hide panel (])'}
        onMouseDown={(e) => e.stopPropagation()}
      >
        {side === 'left' ? '‹' : '›'}
      </button>
    </div>
  );
}
