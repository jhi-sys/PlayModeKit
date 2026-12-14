using UnityEngine;
using UnityEngine.UI;
public class PilotButton : MonoBehaviour {
    public bool pressed;
    void Start() { GetComponent<Button>().onClick.AddListener(() => pressed = true); }
}
