import { Construction } from "lucide-react";

type PlaceholderPageProps = { title: string; description: string };

export function PlaceholderPage({ title, description }: PlaceholderPageProps) {
  return (
    <div className="page placeholder-page">
      <p className="eyebrow">PLANNED MODULE</p>
      <h1>{title}</h1>
      <div className="placeholder-panel"><Construction size={24} /><div><strong>按里程碑实现</strong><p>{description}</p><span>当前界面只声明模块边界，不会执行未完成的系统操作。</span></div></div>
    </div>
  );
}
