import { Users } from "lucide-react";
import { useTranslation } from "../i18n";

/** Szkielet zakładki „Znajomi” (wczesna alfa): bez zapytań sieciowych, bez danych i bez akcji. */
export default function FriendsView() {
  const { t } = useTranslation();
  return (
    <div className="page">
      <div className="section-head">
        <h1>{t("nav.friends")}<span className="badge beta">ALPHA</span></h1>
      </div>
      <section className="panel pad-lg friends-stub">
        <Users size={28} />
        <b>{t("friends.stubTitle")}</b>
        <p className="muted">{t("friends.stubText")}</p>
      </section>
    </div>
  );
}
