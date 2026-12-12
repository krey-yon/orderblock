"use client";

import { useEffect, useRef, useState } from "react";
import {
  ArrowRightIcon,
  AvatarIcon,
  BookIcon,
  CandlesIcon,
  ChevronsLeftIcon,
  CommunityIcon,
  HomeIcon,
  LockIcon,
  LogoIcon,
  LogoutIcon,
  MenuIcon,
  MessageIcon,
  MoonIcon,
  PlayCircleIcon,
  SettingsIcon,
  SunIcon,
} from "@/components/orderblock/icons";
import type { ThemeMode } from "@/types/orderblock";

interface SidebarProps {
  theme: ThemeMode;
  onThemeChange: (mode: ThemeMode) => void;
  onToggleRail: () => void;
  onCloseMobile: () => void;
}

export function Sidebar({
  theme,
  onThemeChange,
  onToggleRail,
  onCloseMobile,
}: SidebarProps) {
  const [accountOpen, setAccountOpen] = useState(false);
  const [menuPos, setMenuPos] = useState<{ left: number; bottom: number }>({
    left: 12,
    bottom: 64,
  });
  const meBtnRef = useRef<HTMLButtonElement | null>(null);
  const menuRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    const handleOutside = (e: MouseEvent) => {
      if (!accountOpen) return;
      const target = e.target as Node | null;
      if (
        target &&
        !menuRef.current?.contains(target) &&
        !meBtnRef.current?.contains(target)
      ) {
        setAccountOpen(false);
      }
    };
    document.addEventListener("click", handleOutside);
    return () => document.removeEventListener("click", handleOutside);
  }, [accountOpen]);

  const handleToggleAccount = () => {
    if (meBtnRef.current) {
      const r = meBtnRef.current.getBoundingClientRect();
      setMenuPos({
        left: Math.max(12, r.left),
        bottom: window.innerHeight - r.top + 8,
      });
    }
    setAccountOpen((prev) => !prev);
  };

  return (
    <>
      <aside className="side">
        <div className="side-top">
          <a href="#orderblock" aria-label="OrderBlock home">
            <span className="brand-mark">
              <LogoIcon className="ic" />
              <b>OrderBlock</b>
            </span>
          </a>
          <button
            className="btn ghost icon sm side-collapse"
            type="button"
            id="railToggle"
            aria-label="Collapse menu"
            title="Toggle sidebar"
            onClick={onToggleRail}
          >
            <ChevronsLeftIcon className="ic" />
          </button>
        </div>

        <nav className="nav">
          <a href="#home" className="c-brand">
            <HomeIcon className="ic" />
            <span>Home</span>
          </a>
          <a href="#orderblock" className="c-green on">
            <CandlesIcon className="ic" />
            <span>Order Block</span>
            <LockIcon className="ic sm nav-lock" />
          </a>
          <div className="nav-label">Grow</div>
          <a href="#journal" className="c-amber">
            <BookIcon className="ic" />
            <span>Trading Journal</span>
            <LockIcon className="ic sm nav-lock" />
          </a>
          <a href="#learn" className="c-sky">
            <PlayCircleIcon className="ic" />
            <span>Learning Videos</span>
            <LockIcon className="ic sm nav-lock" />
          </a>
          <div className="nav-label">Together</div>
          <a href="#community" className="c-pink">
            <CommunityIcon className="ic" />
            <span>Community</span>
          </a>
          <a href="#feedback" className="c-teal">
            <MessageIcon className="ic" />
            <span>Feedback</span>
            <LockIcon className="ic sm nav-lock" />
          </a>
          <div className="nav-label">Account</div>
          <a href="#settings" className="c-violet">
            <SettingsIcon className="ic" />
            <span>Settings</span>
          </a>
        </nav>

        <div className="side-foot">
          <a className="side-unlock" href="#checkout">
            <span className="su-ic">
              <LockIcon className="ic" />
            </span>
            <span className="su-t">
              <b>Access Locked</b>
              <em>Unlock all for ₹22 a day</em>
            </span>
            <ArrowRightIcon className="ic sm su-go" />
          </a>

          <div className="row between">
            <span className="mkt closed" title="Market opens at 09:15 IST">
              <span className="dot" />
              <span className="mkt-text">Opens 09:15</span>
            </span>
            <div
              className="theme-toggle"
              id="themeToggle"
              role="radiogroup"
              aria-label="Colour theme"
              data-mode={theme}
            >
              <button
                type="button"
                role="radio"
                data-set="light"
                aria-label="Light theme"
                aria-checked={theme === "light"}
                onClick={() => onThemeChange("light")}
              >
                <SunIcon className="ic" />
              </button>
              <button
                type="button"
                role="radio"
                data-set="dark"
                aria-label="Dark theme"
                aria-checked={theme === "dark"}
                onClick={() => onThemeChange("dark")}
              >
                <MoonIcon className="ic" />
              </button>
            </div>
          </div>

          <button
            ref={meBtnRef}
            className="me"
            type="button"
            id="meBtn"
            aria-label="Account menu"
            onClick={(e) => {
              e.stopPropagation();
              handleToggleAccount();
            }}
          >
            <span className="avatar" aria-hidden="true">
              <AvatarIcon />
            </span>
            <span className="who">
              <b>Vikas</b>
              <span>Guest access</span>
            </span>
          </button>
        </div>
      </aside>

      <div className="scrim" id="scrim" onClick={onCloseMobile} />

      <div
        ref={menuRef}
        className="menu"
        id="accountMenu"
        hidden={!accountOpen}
        style={{
          left: `${menuPos.left}px`,
          bottom: `${menuPos.bottom}px`,
        }}
      >
        <a href="#settings" onClick={() => setAccountOpen(false)}>
          <SettingsIcon className="ic" />
          <span>Settings</span>
        </a>
        <hr />
        <button
          className="danger"
          type="button"
          id="signOutBtn"
          onClick={() => setAccountOpen(false)}
        >
          <LogoutIcon className="ic" />
          <span>Sign out</span>
        </button>
      </div>
    </>
  );
}

export function MobileTopbar({ onOpenMobile }: { onOpenMobile: () => void }) {
  return (
    <header className="topbar obbar">
      <div className="ttl">
        <button
          className="btn ghost icon menu-btn"
          type="button"
          id="mobileMenuBtn"
          aria-label="Open menu"
          onClick={onOpenMobile}
        >
          <MenuIcon className="ic" />
        </button>
        <h1>Order Block</h1>
      </div>
      <div className="actions">
        <span className="mkt closed">
          <span className="dot" />
          <span className="mkt-text">Opens 09:15</span>
        </span>
        <a className="unlock-btn" href="#checkout">
          <LockIcon className="ic sm" />
          <span>Unlock</span>
        </a>
      </div>
    </header>
  );
}
