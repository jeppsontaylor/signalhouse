import { useNavigate } from 'react-router-dom';

export default function FeedbackWidget() {
  const navigate = useNavigate();

  return (
    <div className="feedback-widget-container">
      <button className="feedback-fab" onClick={() => navigate('/app/roadmap')} title="Improve Signal House">
        <span className="icon">💡</span> Improve the Product
      </button>
    </div>
  );
}
