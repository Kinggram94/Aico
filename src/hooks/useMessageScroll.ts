import { useCallback, useEffect, useRef, useState } from "react";

interface VirtualizerLike {
  getTotalSize: () => number;
  scrollToIndex: (index: number, options?: { align?: "start" | "center" | "end" }) => void;
  measure: () => void;
}

interface MessageScrollOptions {
  currentId: string | null;
  messagesLength: number;
  lastRole: string | undefined;
  contentLength: number;
  reasoningLength: number;
  loading: boolean;
  autoScroll: boolean;
  virtual: boolean;
  virtualizer: VirtualizerLike;
}

export function useMessageScroll({
  currentId,
  messagesLength,
  lastRole,
  contentLength,
  reasoningLength,
  loading,
  autoScroll,
  virtual,
  virtualizer,
}: MessageScrollOptions) {
  const scrollRef = useRef<HTMLDivElement>(null);
  const pinning = useRef(false);
  const pinTimer = useRef<ReturnType<typeof setTimeout>>();
  const settleTimer = useRef<ReturnType<typeof setTimeout>>();
  const previousCount = useRef(0);
  const previousConversation = useRef<string | null>(null);
  const [stick, setStick] = useState(true);
  const [showJump, setShowJump] = useState(false);
  const stickRef = useRef(true);
  const autoScrollRef = useRef(autoScroll);

  useEffect(() => {
    stickRef.current = stick;
  }, [stick]);

  useEffect(() => {
    autoScrollRef.current = autoScroll;
  }, [autoScroll]);

  const pinToBottom = useCallback(() => {
    const element = scrollRef.current;
    if (!element) return;
    pinning.current = true;
    element.scrollTop = element.scrollHeight;
    if (pinTimer.current) clearTimeout(pinTimer.current);
    pinTimer.current = setTimeout(() => {
      pinning.current = false;
    }, 320);
  }, []);

  /** 用户主动上滑：立即停止所有自动吸底，清掉 settle 循环。 */
  const detachFromBottom = useCallback(() => {
    stickRef.current = false;
    pinning.current = false;
    if (settleTimer.current) clearTimeout(settleTimer.current);
    setStick(false);
    setShowJump(true);
  }, []);

  const scrollToBottom = useCallback(
    (settle = false) => {
      stickRef.current = true;
      setStick(true);
      setShowJump(false);
      if (settle) {
        if (settleTimer.current) clearTimeout(settleTimer.current);
      }
      pinToBottom();
      if (!settle) return;
      const started = Date.now();
      const tick = () => {
        if (!stickRef.current) return;
        pinToBottom();
        if (Date.now() - started < 3200) {
          settleTimer.current = setTimeout(tick, 50);
        }
      };
      tick();
    },
    [virtual, messagesLength, virtualizer, pinToBottom],
  );

  const jumpToBottom = useCallback(() => {
    scrollToBottom(virtual);
  }, [scrollToBottom, virtual]);

  useEffect(() => {
    const switched = previousConversation.current !== currentId;
    if (switched) {
      previousConversation.current = currentId;
      previousCount.current = 0;
    }
    if (messagesLength === 0) {
      const element = scrollRef.current;
      if (element) element.scrollTop = 0;
      stickRef.current = false;
      setStick(false);
      setShowJump(false);
      previousCount.current = 0;
      return;
    }
    const firstLoad = previousCount.current === 0;
    const countChanged = messagesLength !== previousCount.current;
    previousCount.current = messagesLength;
    if (!autoScroll) return;
    if (switched || firstLoad) {
      setStick(true);
      setShowJump(false);
      scrollToBottom(virtual);
      return;
    }
    // 只有真正新增了用户消息才强制回到底部；流式内容、assistant 占位和
    // loading 变化不能把已经上滑阅读的用户重新拽回去。
    if (countChanged && lastRole === "user") {
      stickRef.current = true;
      setStick(true);
    }
    if (!stickRef.current) return;
    if (countChanged) scrollToBottom(true);
    else pinToBottom();
    setShowJump(false);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [currentId, messagesLength, contentLength, reasoningLength, loading, autoScroll, lastRole]);

  useEffect(() => {
    if (messagesLength === 0) return;
    const element = scrollRef.current;
    const content = element?.firstElementChild;
    if (!element || !content) return;
    const observer = new ResizeObserver(() => {
      if (!stickRef.current || !autoScrollRef.current) return;
      pinning.current = true;
      element.scrollTop = element.scrollHeight;
      setShowJump(false);
      if (pinTimer.current) clearTimeout(pinTimer.current);
      pinTimer.current = setTimeout(() => {
        pinning.current = false;
      }, 320);
    });
    observer.observe(content);
    return () => observer.disconnect();
  }, [messagesLength, virtual, loading]);

  const totalSize = virtualizer.getTotalSize();

  useEffect(() => {
    if (!autoScroll || !stickRef.current || messagesLength === 0) return;
    pinToBottom();
    setShowJump(false);
  }, [totalSize, autoScroll, stick, pinToBottom, contentLength, reasoningLength, messagesLength]);

  useEffect(
    () => () => {
      if (pinTimer.current) clearTimeout(pinTimer.current);
      if (settleTimer.current) clearTimeout(settleTimer.current);
    },
    [],
  );

  const pointerActive = useRef(false);

  const onScroll = () => {
    const element = scrollRef.current;
    if (!element) return;
    // 程序化吸底产生的滚动事件：不改变吸附状态，避免和用户滚轮互相打架。
    if (pinning.current) return;
    const distance = element.scrollHeight - element.scrollTop - element.clientHeight;
    if (distance < 8) {
      stickRef.current = true;
      setStick(true);
      setShowJump(false);
      return;
    }
    if (distance >= 96) {
      setShowJump(true);
      if (pointerActive.current && stickRef.current) {
        stickRef.current = false;
        setStick(false);
      }
    }
  };

  const onWheel = (event: React.WheelEvent<HTMLDivElement>) => {
    if (event.deltaY < 0) {
      detachFromBottom();
      return;
    }
    if (event.deltaY <= 0) return;
    const element = scrollRef.current;
    if (!element) return;
    const distance = element.scrollHeight - element.scrollTop - element.clientHeight;
    // 只有重新滚到最底部才恢复自动吸底，半途不抢鼠标。
    if (distance < 8) {
      stickRef.current = true;
      setStick(true);
      setShowJump(false);
    }
  };

  const onPointerDown = () => {
    pointerActive.current = true;
    // 让滚动条拖动立即生效，不被上一次程序化吸底的 320ms 标记吞掉。
    pinning.current = false;
  };
  const onPointerUp = () => {
    pointerActive.current = false;
  };

  return {
    scrollRef,
    showJump,
    scrollToBottom,
    jumpToBottom,
    onScroll,
    onWheel,
    onPointerDown,
    onPointerUp,
  };
}
