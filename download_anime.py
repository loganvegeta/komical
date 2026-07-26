import urllib.request
import os

assets_dir = os.path.expanduser("~/.komical/assets")
os.makedirs(assets_dir, exist_ok=True)

urls = [
    "https://images.unsplash.com/photo-1578632767115-351597cf2477?w=600&q=80",
    "https://images.unsplash.com/photo-1541562232579-512a21360020?w=600&q=80",
    "https://images.unsplash.com/photo-1607604276583-eef5d076aa5f?w=600&q=80"
]

for i, url in enumerate(urls):
    path = os.path.join(assets_dir, f"anime_{i}.jpg")
    if not os.path.exists(path):
        urllib.request.urlretrieve(url, path)
        print(f"Downloaded {path}")
