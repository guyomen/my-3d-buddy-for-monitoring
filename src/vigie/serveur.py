"""Le serveur web : la page, et l'état du PC en JSON. Lecture seule, rien n'est modifiable depuis la page."""
import logging
import threading
import webbrowser

from flask import Flask, jsonify

from . import config
from .moniteur import Moniteur


def creer_app(moniteur):
    app = Flask(__name__, static_url_path="")

    @app.get("/")
    def page():
        return app.send_static_file("index.html")

    @app.get("/api/etat")
    def etat():
        return jsonify(moniteur.instantane())

    @app.get("/api/historique")
    def historique():
        reglages = moniteur.cfg["capteurs"]
        return jsonify({"intervalle": reglages["intervalle"], "duree": reglages["historique"] * 60,
                        "points": moniteur.historique()})

    @app.after_request
    def sans_cache(reponse):
        reponse.headers["Cache-Control"] = "no-cache"
        return reponse

    return app


def main():
    logging.basicConfig(format="[%(name)s] %(message)s", level=logging.INFO)
    logging.getLogger("werkzeug").setLevel(logging.WARNING)      # sinon une ligne par relevé
    try:
        cfg = config.charger()
    except config.ConfigInvalide as e:
        raise SystemExit(str(e)) from e
    moniteur = Moniteur(cfg)
    moniteur.demarrer()
    serveur = cfg["serveur"]
    adresse = f"http://127.0.0.1:{serveur['port']}"
    print(f"La vigie est à son poste : {adresse}  (Ctrl+C pour arrêter)")
    if serveur["navigateur"]:
        threading.Timer(1, webbrowser.open, [adresse]).start()
    creer_app(moniteur).run(host=serveur["hote"], port=serveur["port"], threaded=True)


if __name__ == "__main__":
    main()
