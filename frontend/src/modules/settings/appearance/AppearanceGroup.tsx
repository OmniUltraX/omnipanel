import type { ReactNode } from "react";

export interface AppearanceGroupProps {
  title: string;
  desc: string;
  icon: ReactNode;
  children: ReactNode;
}

/** 外观设置页的分组卡片：统一图标、标题、描述与内容槽位。 */
export function AppearanceGroup({ title, desc, icon, children }: AppearanceGroupProps) {
  return (
    <section className="ap-group">
      <header className="ap-group__head">
        <span className="ap-group__icon" aria-hidden>
          {icon}
        </span>
        <div className="ap-group__heading">
          <h3 className="ap-group__title">{title}</h3>
          <p className="ap-group__desc">{desc}</p>
        </div>
      </header>
      <div className="ap-group__body">{children}</div>
    </section>
  );
}