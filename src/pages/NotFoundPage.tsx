import { Link } from "react-router";

export function NotFoundPage() {
  return (
    <div className="page placeholder-page">
      <p className="eyebrow">ROUTE NOT FOUND</p>
      <h1>页面不存在</h1>
      <div className="placeholder-panel">
        <div><strong>这个地址没有对应模块</strong><p>返回概览页继续管理本地服务。</p><Link to="/">返回概览</Link></div>
      </div>
    </div>
  );
}
