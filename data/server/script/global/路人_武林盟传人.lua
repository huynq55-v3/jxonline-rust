-- Võ Lâm Minh Truyền Nhân (bỏ sự kiện VNG)

Include("\\script\\task\\newtask\\education\\jiaoyutasknpc.lua")
Include("\\script\\task\\newtask\\newtask_head.lua")

function main()
    local Uworld1000 = nt_getTask(1000)
    if (Uworld1000 == 340) or (Uworld1000 == 350) then
        education_wulinmengchuanren()
        return
    end

    Say("Võ Lâm Minh Truyền Nhân: Thời thế loạn lạc, chỉ vì nền giả đạo chính phái, tạo phúc chúng sinh. Có thể mới hy vọng trở thành một đại hiệp được mọi người ngưỡng mộ.", 3,
        "Nhận điểm danh vọng (chơi nhiều giờ)/W33_prise",
        "Liên quan đến phúc duyên/OnAbout",
        "Hủy bỏ/OnCancel")
end

function OnAbout()
    Talk(1, "", "Phúc duyên và danh vọng giúp ích rất nhiều trên con đường hành tẩu giang hồ.")
end

function W33_prise()
    local Uworld33 = GetTask(33)
    if (GetGameTime() - Uworld33 >= 43200) then
        SetTask(33, GetGameTime())
        Talk(1, "", "Võ Lâm Minh Truyền Nhân: Nỗ lực của ngươi ta đều nhìn thấy! Tiền đồ sáng lạn không xa! Tiếp tục cố gắng nhé!")
        local i = random(0, 99)
        if (i < 19) then
            AddRepute(1)
            Msg2Player("Bạn nhận được tăng 1 điểm danh vọng.")
        elseif (i < 36) then
            AddRepute(2)
            Msg2Player("Bạn nhận được tăng 2 điểm danh vọng.")
        elseif (i < 51) then
            AddRepute(3)
            Msg2Player("Bạn nhận được tăng 3 điểm danh vọng.")
        else
            AddRepute(5)
            Msg2Player("Bạn nhận được tăng 5 điểm danh vọng.")
        end
    else
        Say("Võ Lâm Minh Truyền Nhân: Điều kiện của ngươi hiện nay không đủ để nhận điểm danh vọng. Vì tương lai của mình, hãy cố lên!", 0)
    end
end

function OnCancel()
end
