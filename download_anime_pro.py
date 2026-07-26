import urllib.request
import os

assets_dir = os.path.expanduser("~/.komical/assets")
os.makedirs(assets_dir, exist_ok=True)

urls = [
    "https://images.unsplash.com/photo-1542204165-65bf26472b9b?w=600&q=80",
    "https://images.unsplash.com/photo-1518709268805-4e9042af9f23?w=600&q=80",
    "https://images.unsplash.com/photo-1623326349911-396558296a29?w=600&q=80"
]

for i, url in enumerate(urls):
    path = os.path.join(assets_dir, f"anime_{i}.jpg")
    urllib.request.urlretrieve(url, path)
    print(f"Downloaded {path}")
